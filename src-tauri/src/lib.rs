//! Insideout: a local macOS system monitor. The contract with the interface is docs/CONTRACT.md.
pub mod accessories;
pub mod actions;
pub mod alerts;
mod commands;
mod engine;
pub mod history;
mod icons;
pub mod info;
pub mod projects;
pub mod sample;
mod settings;
mod sound_bridge;
pub mod sys;
pub mod types;
mod ui;

use engine::Core;
use std::sync::Arc;
use tauri::{Manager, RunEvent};

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| ui::main_window::open(app, None)))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .menu(ui::menu::build)
        .on_menu_event(|app, e| ui::menu::handle(app, e.id().as_ref()))
        .invoke_handler(tauri::generate_handler![
            commands::get_static,
            commands::get_snapshot,
            commands::get_recent,
            commands::get_processes,
            commands::search,
            commands::get_history,
            commands::get_history_apps,
            commands::get_sensors,
            commands::get_projects,
            commands::app_icon,
            commands::app_action,
            commands::process_action,
            commands::get_alerts,
            commands::clear_alerts,
            commands::get_settings,
            commands::set_settings,
            commands::clear_history,
            commands::history_size,
            commands::open_data_dir,
            commands::reveal,
            commands::copy_png,
            commands::save_png,
            commands::set_view,
            commands::open_main,
            commands::notch_geometry,
            commands::notch_state,
            commands::sound_state,
            commands::sound_set,
            commands::quit_app,
        ])
        .setup(|app| {
            let core = Arc::new(Core::new(app.path().app_data_dir()?));
            app.manage(core.clone());
            let handle = app.handle().clone();
            let settings = core.settings.read().unwrap().clone();
            if let Err(e) = commands::apply_settings(&handle, None, &settings) {
                eprintln!("{e}");
            }
            ui::notch::watch_screens();
            ui::tray::refresh(&handle, &settings, None);
            ui::main_window::open(&handle, None);
            engine::start(handle, core);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Insideout could not start");

    app.run(|app, event| match event {
        // closing the last window leaves the menu bar item and island running
        RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        RunEvent::Reopen { .. } => ui::main_window::open(app, None),
        RunEvent::Exit => {
            if let Some(core) = app.try_state::<Arc<Core>>() {
                core.shutdown();
            }
        }
        _ => {}
    });
}
