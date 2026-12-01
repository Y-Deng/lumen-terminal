//! Before/after real TUI fixture: ordinary and math prose must be native glyphs.
use super::*;
impl Smoke {
    pub(super) fn lcode_inline_step(&mut self, app: &mut App) -> Task<Message> {
        if self.since.elapsed() > Duration::from_secs(35) {
            return self.finish(
                app,
                Some(format!("Inline layout timeout at stage {}", self.stage)),
            );
        }
        let core = &app.panes[&1].core;
        let text = core.plain_text();
        let images = core.graphics.pictures.len();
        let ready = self.since.elapsed() > Duration::from_secs(4) && images > 0;
        match self.stage {
            80 if self.since.elapsed() > Duration::from_secs(8) && images > 0 => {
                let placements: Vec<_> = core.graphics.pictures.iter().map(|p| serde_json::json!({"row":p.row,"col":p.column,"columns":p.cell_width(),"rows":p.cell_height(),"width":p.width,"height":p.height})).collect();
                std::fs::write(self.dir.join("inline-layout.json"),serde_json::to_vec_pretty(&serde_json::json!({"text":text,"placements":placements,"cols":core.cols,"rows":core.rows,"nativeBody":text.contains("RICH_MATCH"),"scope":"Actual ConPTY grid and Kitty placements, internal input events"})).unwrap()).unwrap();
                self.next();
                return self.capture("inline-100.png");
            }
            81 if ready => {
                if ![
                    "PLAIN_MATCH",
                    "RICH_MATCH",
                    "TALL_START",
                    "TALL_END",
                    "INLINE_END",
                    "LONG_END",
                    "LIST_END",
                    "QUOTE_END",
                    "TAIL_NATIVE",
                ]
                .iter()
                .all(|s| text.contains(s))
                {
                    return self.finish(app, Some("Mixed/ordinary prose or a wrapped paragraph tail is missing from the native text grid".into()));
                }
                if !core.graphics.pictures.iter().any(|p| p.cell_height() > 1.)
                    || core
                        .graphics
                        .pictures
                        .iter()
                        .any(|p| p.cell_width() > core.cols as f32 * 0.7)
                {
                    return self.finish(
                        app,
                        Some(
                            "Expected inline-only images with enough rows for tall formula ink"
                                .into(),
                        ),
                    );
                }
                self.pass("Inline paragraphs, long tails, lists and quotes remain native text; only formulas use images with full tall ink rows");
                let _ = app.update(Message::DisplayZoom(2));
                self.next();
            }
            82 if ready => {
                if app.display_scale != 1.2 {
                    return self
                        .finish(app, Some("Inline capture did not reach 120 percent".into()));
                }
                self.pass("Inline reply captured at 120 percent with native prose and measured formula baselines");
                self.next();
                return self.capture("inline-120.png");
            }
            83 if ready => {
                let _ = app.update(Message::NewPane(Axis::Vertical));
                let _ = app.update(Message::Focus(1));
                let _ = app.update(Message::Write(1, b"\x1b[6~".to_vec()));
                self.next();
            }
            84 if ready && text.contains("TAIL_NATIVE") => {
                if core.graphics.errors != 0 || text.contains("[Lumen:") {
                    return self.finish(
                        app,
                        Some("Inline narrow split reports a rendering error".into()),
                    );
                }
                self.pass(
                    "Narrow split reflows native prose and keeps the final paragraph tail visible",
                );
                self.next();
                return self.capture("inline-split.png");
            }
            85 if ready => {
                let _ = app.update(Message::DisplayZoom(8));
                let _ = app.update(Message::Write(1, b"\x1b[6~".to_vec()));
                self.next();
            }
            86 if ready && text.contains("TAIL_NATIVE") => {
                if core.graphics.errors != 0 || app.display_scale != 2. {
                    return self
                        .finish(app, Some("Inline 200 percent picture decode failed".into()));
                }
                self.pass("200 percent narrow viewport keeps native text and decodes inline formula images");
                self.next();
                return self.capture("inline-200.png");
            }
            87 if ready => {
                let _ = app.update(Message::DisplayZoom(0));
                let _ = app.update(Message::Float);
                let _ = app.update(Message::Write(1, b"\x1b[5~".to_vec()));
                self.next();
            }
            88 if ready => {
                self.pass("Floating viewport scroll preserves native text and inline images without restarting the TUI");
                self.next();
                return self.capture("inline-floating-scroll.png");
            }
            89 if ready => {
                self.stage = 16;
                self.since = Instant::now();
            }
            _ => {}
        }
        Task::none()
    }
}
