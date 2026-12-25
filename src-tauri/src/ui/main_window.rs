//! The Dock window. It is destroyed on close and built again when needed.
use crate::engine::Core;
use std::sync::Arc;
use std::time::Duration;
use tauri::utils::config::Color;
use tauri::{AppHandle, Emitter, LogicalPosition, Manager, Theme, TitleBarStyle, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

pub fn theme(name: &str) -> Option<Theme> {
    match name {
        "dark" => Some(Theme::Dark),
        "light" => Some(Theme::Light),
        _ => None,
    }
}

fn reveal(app: &AppHandle, w: &WebviewWindow) {
    let _ = w.show();
    let _ = w.unminimize();
    let _ = w.set_focus();
    let core = app.state::<Arc<Core>>();
    if let Some(page) = core.pending_page.lock().unwrap().take() {
        let _ = app.emit_to("main", "navigate", page);
    }
    core.poke();
}

fn create(app: &AppHandle) -> tauri::Result<()> {
    let core = app.state::<Arc<Core>>();
    let setting = core.settings.read().unwrap().theme.clone();
    let background = if setting == "light" { Color(250, 250, 251, 255) } else { Color(10, 10, 11, 255) };
    let w = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("Insideout")
        .inner_size(1120.0, 740.0)
        .min_inner_size(860.0, 560.0)
        .title_bar_style(TitleBarStyle::Overlay)
        .hidden_title(true)
        .traffic_light_position(LogicalPosition::new(18.0, 20.0))
        .visible(false)
        .background_color(background)
        .theme(theme(&setting))
        .center()
        .build()?;
    let handle = app.clone();
    w.on_window_event(move |e| {
        let core = handle.state::<Arc<Core>>();
        match e {
            WindowEvent::Destroyed => {
                *core.view.lock().unwrap() = None;
                core.poke();
            }
            WindowEvent::Focused(_) | WindowEvent::Resized(_) => core.poke(),
            _ => {}
        }
    });
    // show even if the page never reports that it painted
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1500));
        let h = handle.clone();
        let _ = handle.run_on_main_thread(move || {
            if let Some(w) = h.get_webview_window("main") {
                if !w.is_visible().unwrap_or(true) && !w.is_minimized().unwrap_or(false) {
                    reveal(&h, &w);
                }
            }
        });
    });
    Ok(())
}

/// Shows the main window on `page`. A new window stays hidden until the page calls this again.
pub fn open(app: &AppHandle, page: Option<String>) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(page) = page {
            *handle.state::<Arc<Core>>().pending_page.lock().unwrap() = Some(page);
        }
        match handle.get_webview_window("main") {
            Some(w) => reveal(&handle, &w),
            None => {
                if let Err(e) = create(&handle) {
                    eprintln!("Could not open the window: {e}");
                }
            }
        }
    });
}
