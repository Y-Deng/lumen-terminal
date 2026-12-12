//! Real ConPTY round-trip using the bundled CLI, followed by a Neovim handoff.
use super::*;
use crate::app::objects::Picker;
use iced::keyboard::{key::Named, Key, Modifiers as Mods};
use lumen_protocol::ObjectKind as Kind;

impl Smoke {
    pub(super) fn object_step(&mut self, app: &mut App) -> Task<Message> {
        let dt = self.since.elapsed();
        let core = &app.panes[&1].core;
        let text = core.plain_text();
        let pictures = &core.graphics.pictures;
        let visible = Picker::open(1, core);
        let sources: Vec<_> = visible.iter().flat_map(Picker::sources).collect();
        let has = |kind| sources.iter().any(|s| s.kind == kind);
        let toggle = |app: &mut App| Self::key(app, "o", Mods::CTRL | Mods::SHIFT);
        let write = |app: &mut App, s: &str| {
            let _ = app.update(Message::Write(1, format!("{s}\r").into_bytes()));
        };
        if dt > Duration::from_secs(30) {
            let detail = format!(
                "Object check timed out at {}, sources: {:?}",
                self.stage,
                sources.iter().map(|s| &s.kind).collect::<Vec<_>>()
            );
            return self.finish(app, Some(detail));
        }
        if dt < Duration::from_millis(450) {
            return Task::none();
        }
        match self.stage {
            0 if text.contains("PS ") => {
                write(app, "lumen demo");
                self.next();
            }
            1 if has(Kind::Math)
                && has(Kind::Table)
                && has(Kind::Plot)
                && text.matches("PS ").count() >= 2 =>
            {
                self.pass("PowerShell returns after Markdown, math, table and plot in one pane");
                self.next();
                return self.capture("objects-demo.png");
            }
            2 => {
                toggle(app);
                self.next();
            }
            3 if app.objects.is_some() => {
                self.pass("Ctrl+Shift+O opens badges for visible shell objects");
                self.next();
                return self.capture("objects-badges.png");
            }
            4 => {
                let code = char::from(b'a' + (sources.len() - 1) as u8).to_string();
                Self::key(app, &code, Mods::empty());
                Self::key(app, "=", Mods::empty());
                self.next();
            }
            5 if app.objects.is_some() => {
                self.next();
                return self.capture("objects-zoom.png");
            }
            6 => {
                Self::key(app, "s", Mods::empty());
                self.next();
            }
            7 if self
                .dir
                .join("exports")
                .read_dir()
                .is_ok_and(|mut entries| {
                    entries.any(|e| e.ok().is_some_and(|e| image::open(e.path()).is_ok()))
                }) =>
            {
                self.pass("Keyboard selection, zoom and non-overwriting PNG export");
                write(app, "@('name,value','Lumen,2') | lumen table");
                self.next();
            }
            8 if sources
                .iter()
                .any(|s| s.kind == Kind::Table && s.source.contains("Lumen,2")) =>
            {
                self.pass("Real PowerShell CSV pipe retains source text");
                write(app, "lumen show '中文 image.png'");
                self.next();
            }
            9 if sources
                .iter()
                .any(|s| s.kind == Kind::Image && s.source.ends_with("中文 image.png")) =>
            {
                self.pass("Image from a path containing spaces and CJK characters");
                write(app, "lumen show preview.pdf --page 2");
                self.next();
            }
            10 if sources.iter().any(|s| {
                s.kind == Kind::Pdf && s.origin.as_ref().is_some_and(|o| o.contains("2/"))
            }) =>
            {
                self.pass("PDF page 2 as a shell object");
                self.next();
                return self.capture("objects-pdf.png");
            }
            11 => {
                write(app, "1..45 | ForEach-Object { 'LINE ' + $_ }");
                self.next();
            }
            12 if text.contains("LINE 45")
                && !has(Kind::Pdf)
                && pictures.iter().any(|i| i.row < 0 && i.object.is_some()) =>
            {
                self.pass("Offscreen shell media stays in history and leaves the active picker");
                let _ = app.update(Message::Scroll(1, 15));
                self.next();
            }
            13 if has(Kind::Pdf) => {
                self.pass("Scrollback brings back the PDF and its original source");
                self.next();
                return self.capture("objects-history.png");
            }
            14 => {
                let _ = app.update(Message::Scroll(1, -5000));
                write(app, "nvim inline.md");
                self.next();
            }
            15 if sources
                .iter()
                .any(|s| s.kind == Kind::Math && s.source.contains("E=mc")) =>
            {
                self.pass("Neovim inline formulas expose the TeX source");
                toggle(app);
                self.next();
            }
            16 if app.objects.is_some() => {
                self.next();
                return self.capture("objects-neovim.png");
            }
            17 => {
                Self::key(app, "a", Mods::empty());
                Self::key(app, "e", Mods::empty());
                self.next();
            }
            18 if app
                .objects
                .as_ref()
                .is_some_and(|p| p.hint().contains("Neovim 临时窗口")) =>
            {
                self.next();
                return app.object_key(Key::Named(Named::Enter), "", false);
            }
            19 if dt > Duration::from_millis(1100) => {
                write(app,":lua vim.fn.writefile({vim.bo.buftype, vim.api.nvim_buf_get_lines(0,0,1,false)[1] or ''}, 'scratch-check.txt')");
                self.next();
            }
            20 if std::fs::read_to_string(self.dir.join("scratch-check.txt")).is_ok_and(|s| {
                s.starts_with("nofile") && s.lines().nth(1).is_some_and(|s| !s.is_empty())
            }) =>
            {
                self.pass("Confirmed transfer opened a populated Neovim scratch buffer");
                self.next();
                return self.capture("objects-scratch.png");
            }
            21 => {
                write(app, ":qa!");
                self.next();
            }
            22 if text.contains("PS ") => {
                write(app, r"lumen math '\frac{1}{2}'");
                self.next();
            }
            23 if sources
                .iter()
                .any(|s| s.kind == Kind::Math && s.source == r"\frac{1}{2}") =>
            {
                self.pass("New shell formula after returning from an alternate screen");
                write(app, "Clear-Host");
                self.next();
            }
            24 if visible.is_none() && core.graphics.errors == 0 => {
                self.pass("Clear-Host removes visible objects with no graphics errors");
                if std::env::var_os("LUMEN_SDK_PYTHON").is_some()
                    && std::env::var_os("LUMEN_SDK_CPP").is_some()
                {
                    write(
                        app,
                        r"& $env:LUMEN_SDK_PYTHON -B $env:LUMEN_HOME\examples\render.py",
                    );
                    self.next();
                } else {
                    return self.finish(app, None);
                }
            }
            25 if has(Kind::Plot)
                && sources.iter().any(|s| s.source.contains("输入,输出"))
                && sources.iter().any(|s| s.source == "f(x)=x^2") =>
            {
                self.pass("Python SDK emits CJK table, formula and plot through real CLI");
                write(app, "& $env:LUMEN_SDK_CPP");
                self.next();
            }
            26 if sources
                .iter()
                .any(|s| s.kind == Kind::Plot && s.source.contains("0.9375"))
                && sources.iter().any(|s| s.source == "f(x)=1-x^2") =>
            {
                self.pass("C++17 SDK emits data over stdin without command interpolation");
                self.next();
                return self.capture("objects-sdk.png");
            }
            27 if !sources.is_empty() => {
                let last = char::from(b'a' + (sources.len() - 1) as u8).to_string();
                toggle(app);
                Self::key(app, &last, Mods::empty());
                let _ = app.object_key(Key::Named(Named::ArrowRight), "", false);
                if !app.objects.as_ref().is_some_and(|p| {
                    p.hint().contains("x = 0.25") && p.hint().contains("y = 0.9375")
                }) {
                    return self.finish(
                        app,
                        Some("Plot inspector read back different sample values".into()),
                    );
                }
                self.pass("ArrowRight inspects the exact second C++ data point");
                self.stage = 30;
                self.since = Instant::now();
            }
            30 => {
                self.next();
                return self.capture("objects-inspector.png");
            }
            31 => {
                let Ok(screenshot) = image::open(self.dir.join("objects-inspector.png")) else {
                    return Task::none();
                };
                let points = screenshot
                    .to_rgb8()
                    .pixels()
                    .filter(|p| {
                        p[0] > 240 && (200..=222).contains(&p[1]) && (110..=140).contains(&p[2])
                    })
                    .count();
                if points < 8 {
                    return self.finish(
                        app,
                        Some("Data marker obscured by the chart texture".into()),
                    );
                }
                self.pass("Actual wgpu frame shows the sample marker above the chart texture");
                Self::key(app, "v", Mods::empty());
                self.stage = 28;
                self.since = Instant::now();
            }
            28 if app
                .objects
                .as_ref()
                .is_some_and(|p| p.hint().contains("J/K")) =>
            {
                self.pass("Source view for the selected plot");
                self.next();
                return self.capture("objects-source.png");
            }
            29 => {
                return self.finish(app, None);
            }
            _ => (),
        }
        Task::none()
    }
}
