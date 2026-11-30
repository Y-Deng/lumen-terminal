#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app;
mod display;
mod input;
#[cfg(all(test, windows))]
#[path = "acceptance/nvim_probe.rs"]
mod nvim_probe;
mod preview;
mod render_cache;
mod smoke;
#[cfg(all(test, windows))]
#[path = "acceptance/tui_probe.rs"]
mod tui_probe;
mod widget;
use lumen_core::{core, formula, layout};
use lumen_platform::session as backend;

fn main() -> iced::Result {
    let mut args = std::env::args_os().skip(1);
    let mut smoke_dir: Option<std::path::PathBuf> = None;
    let mut native_opencode = false;
    let exe = std::env::current_exe().expect("Executable path");
    let mut root = lumen_platform::paths::runtime_root(&exe).expect("Runtime path");
    let mut cwd = lumen_platform::paths::home()
        .unwrap_or_else(|| std::env::current_dir().expect("Working directory"));
    let mut state = lumen_platform::paths::state_home()
        .unwrap_or_else(|_| cwd.clone())
        .join("layout.json");
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--opencode") => native_opencode = true,
            Some("--self-test") => {
                smoke_dir = Some(
                    args.next()
                        .expect("--self-test requires a new directory")
                        .into(),
                )
            }
            Some("--runtime-dir") => {
                root = args
                    .next()
                    .expect("--runtime-dir requires a directory")
                    .into()
            }
            Some("--cwd") => cwd = args.next().expect("--cwd requires a directory").into(),
            Some("--state-file") => {
                state = args.next().expect("--state-file requires a path").into()
            }
            _ => {
                eprintln!("Usage: lumen-iced [--opencode] [--runtime-dir DIR] [--cwd DIR] [--state-file FILE]");
                return Ok(());
            }
        }
    }
    if let Some(dir) = &smoke_dir {
        if let Err(error) = smoke::prepare(dir) {
            eprintln!("{error}");
            std::process::exit(2);
        }
        state = dir.join("layout.json");
        cwd = dir.clone();
    }
    root = std::path::absolute(root).expect("Absolute runtime path");
    cwd = std::path::absolute(cwd).expect("Absolute working directory");
    state = std::path::absolute(state).expect("Absolute state path");
    #[cfg(target_os = "linux")]
    let cjk_font = std::fs::read(root.join("fonts/NotoSansCJKsc-Regular.otf")).ok();
    #[cfg(target_os = "linux")]
    let symbols_font = std::fs::read(root.join("fonts/SymbolsNerdFontMono-Regular.ttf")).ok();
    let application = iced::application(
        move || {
            let mut app = app::App::new(
                root.clone(),
                cwd.clone(),
                state.clone(),
                smoke_dir.is_some(),
            );
            app.smoke = smoke_dir.clone().map(smoke::Smoke::new);
            if native_opencode {
                app.preview.toggle();
            }
            (
                app,
                if native_opencode {
                    iced::widget::operation::focus("opencode-input")
                } else {
                    iced::Task::none()
                },
            )
        },
        app::App::update,
        app::App::view,
    )
    .title("Lumen Iced — Native Preview")
    .theme(|_: &app::App| iced::Theme::Dark)
    .subscription(app::App::subscription)
    .scale_factor(|app: &app::App| app.display_scale as f32)
    .window_size((1440., 920.))
    .exit_on_close_request(false);
    #[cfg(target_os = "linux")]
    let application = match cjk_font {
        Some(font) => application.font(font),
        None => application,
    };
    #[cfg(target_os = "linux")]
    let application = match symbols_font {
        Some(font) => application.font(font),
        None => application,
    };
    application.run()
}
