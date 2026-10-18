#[cfg(windows)]
mod conpty_runtime;
mod graphics;
pub mod nvim_launcher;
mod preview;
mod terminal;
pub mod yazi_launcher;

use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(terminal::Sessions::default())
        .manage(preview::Previews::default())
        .on_page_load(|webview, payload| {
            if matches!(payload.event(), tauri::webview::PageLoadEvent::Started) {
                webview.state::<terminal::Sessions>().shutdown();
            }
        })
        .invoke_handler(tauri::generate_handler![
            terminal::profiles,
            terminal::create_session,
            terminal::write_session,
            terminal::resize_session,
            terminal::ack_output,
            terminal::close_session,
            graphics::read_graphics_resource,
            preview::pick_preview,
            preview::refresh_preview,
            preview::release_preview,
        ])
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                window.state::<terminal::Sessions>().shutdown();
            }
        })
        .run(tauri::generate_context!())
        .expect("Lumen could not start");
}
