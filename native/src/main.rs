#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod anchors;
mod animation;
mod app;
mod backend;
#[cfg(windows)]
#[path = "../../src-tauri/src/conpty_runtime.rs"]
mod conpty_runtime;
mod core;
mod formula;
mod graphics;
mod input;
mod layout;
#[cfg(test)]
mod nvim_probe;
#[cfg(windows)]
mod process_job;
mod smoke;
mod tracking;
#[cfg(test)]
mod tui_probe;
mod widget;

fn main() -> iced::Result {
    let mut args = std::env::args_os().skip(1);
    let mut smoke_dir: Option<std::path::PathBuf> = None;
    let mut root = std::env::current_exe()
        .expect("Executable path")
        .parent()
        .unwrap()
        .to_path_buf();
    let mut cwd = std::env::var_os("USERPROFILE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap());
    let mut state = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| cwd.clone())
        .join("LumenIced/layout.json");
    while let Some(arg) = args.next() {
        match arg.to_str() {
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
                eprintln!("Usage: lumen-iced [--runtime-dir DIR] [--cwd DIR] [--state-file FILE]");
                return Ok(());
            }
        }
    }
    if let Some(dir) = &smoke_dir {
        smoke::prepare(dir).expect("Use a NEW self-test directory");
        state = dir.join("layout.json");
        cwd = dir.clone();
    }
    root = std::path::absolute(root).expect("Absolute runtime path");
    cwd = std::path::absolute(cwd).expect("Absolute working directory");
    state = std::path::absolute(state).expect("Absolute state path");
    iced::application(
        move || {
            let mut app = app::App::new(
                root.clone(),
                cwd.clone(),
                state.clone(),
                smoke_dir.is_some(),
            );
            app.smoke = smoke_dir.clone().map(smoke::Smoke::new);
            app
        },
        app::App::update,
        app::App::view,
    )
    .title("Lumen Iced — Native Preview")
    .theme(|_: &app::App| iced::Theme::Dark)
    .subscription(app::App::subscription)
    .window_size((1440., 920.))
    .exit_on_close_request(false)
    .run()
}
