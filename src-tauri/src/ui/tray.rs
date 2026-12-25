//! The menu bar item.
use crate::engine::Core;
use crate::types::{Settings, Snapshot};
use std::sync::{Arc, Mutex};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

const ID: &str = "tray";
/// What the menu bar was last asked to show: `None` before the first call,
/// `Some(None)` when there is no item.
static SHOWN: Mutex<Option<Option<String>>> = Mutex::new(None);

fn rate(bps: f64) -> String {
    if bps >= 1e9 {
        format!("{:.1}G", bps / 1e9)
    } else if bps >= 1e6 {
        format!("{:.1}M", bps / 1e6)
    } else {
        format!("{:.0}K", bps / 1e3)
    }
}

pub fn title(settings: &Settings, s: &Snapshot) -> String {
    if settings.tray_style != "figure" {
        return String::new();
    }
    let parts: Vec<String> = settings
        .tray_readings
        .iter()
        .filter_map(|r| {
            Some(match r.as_str() {
                "cpu" => format!("{:.0}%", s.cpu.usage),
                "memory" => format!("{:.0}%", s.memory.used as f64 / s.memory.total.max(1) as f64 * 100.0),
                "gpu" => format!("GPU {:.0}%", s.gpu.usage),
                "network" => format!("↓{} ↑{}", rate(s.network.down_bps), rate(s.network.up_bps)),
                "disk" => format!("R {} W {}", rate(s.disk.read_bps), rate(s.disk.write_bps)),
                "temperature" => {
                    let c = s.thermal.cpu?;
                    let v = if settings.temperature_unit == "f" { c * 9.0 / 5.0 + 32.0 } else { c };
                    format!("{v:.0}°")
                }
                "battery" => format!("{:.0}%", s.energy.battery.as_ref()?.percent),
                _ => return None,
            })
        })
        .collect();
    parts.join("  ")
}

fn build(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "open", "Open Insideout", true, None::<&str>)?,
            &MenuItem::with_id(app, "settings", "Settings…", true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", "Quit Insideout", true, None::<&str>)?,
        ],
    )?;
    TrayIconBuilder::with_id(ID)
        .icon_templated(Image::from_bytes(include_bytes!("../../icons/tray.png"))?)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                let app = tray.app_handle();
                if app.state::<Arc<Core>>().settings.read().unwrap().notch_enabled {
                    let _ = app.emit("notch:toggle", ());
                } else {
                    super::main_window::open(app, None);
                }
            }
        })
        .build(app)?;
    Ok(())
}

/// Creates, updates or removes the item to match the settings. Safe from any thread:
/// tray handles are only touched on the main thread.
pub fn refresh(app: &AppHandle, settings: &Settings, snapshot: Option<&Snapshot>) {
    let text = settings.tray_enabled.then(|| snapshot.map(|s| title(settings, s)).unwrap_or_default());
    let mut shown = SHOWN.lock().unwrap();
    if *shown == Some(text.clone()) {
        return;
    }
    *shown = Some(text.clone());
    drop(shown);
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || match &text {
        Some(t) => {
            if handle.tray_by_id(ID).is_none() {
                if let Err(e) = build(&handle) {
                    eprintln!("Could not add the menu bar item: {e}");
                }
            }
            if let Some(tray) = handle.tray_by_id(ID) {
                let _ = tray.set_title(Some(t));
            }
        }
        None => drop(handle.remove_tray_by_id(ID)),
    });
}
