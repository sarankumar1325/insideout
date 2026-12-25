//! The commands of docs/CONTRACT.md. All are async so none of them can stall the main thread.
use crate::actions::{self, Action};
use crate::engine::Core;
use crate::sample;
use crate::types::*;
use base64::Engine;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;

type Shared<'a> = State<'a, Arc<Core>>;
type R<T> = Result<T, String>;

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> R<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|_| "Something went wrong inside Insideout.".to_string())
}

/// Runs `f` on the main thread and waits for its result.
async fn on_main<T: Send + 'static>(app: &AppHandle, f: impl FnOnce(AppHandle) -> T + Send + 'static) -> R<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || drop(tx.send(f(handle)))).map_err(|_| "Insideout is closing.".to_string())?;
    blocking(move || rx.recv().map_err(|_| "Insideout is closing.".to_string())).await?
}

async fn latest(core: &Shared<'_>) -> R<Arc<sample::Sample>> {
    let core = core.inner().clone();
    blocking(move || core.latest()).await?.ok_or_else(|| "No readings yet.".into())
}

#[tauri::command]
pub async fn get_static(core: Shared<'_>) -> R<StaticInfo> {
    Ok(core.info.clone())
}

#[tauri::command]
pub async fn get_snapshot(core: Shared<'_>) -> R<serde_json::Value> {
    let s = latest(&core).await?;
    serde_json::to_value(&s.snapshot).map_err(|_| "Could not encode the readings.".into())
}

#[tauri::command]
pub async fn get_recent(core: Shared<'_>) -> R<serde_json::Value> {
    latest(&core).await?;
    let recent = core.recent.lock().unwrap();
    serde_json::to_value(&*recent).map_err(|_| "Could not encode the readings.".into())
}

#[tauri::command]
pub async fn get_processes(core: Shared<'_>, app_id: String) -> R<Vec<ProcessInfo>> {
    let s = latest(&core).await?;
    Ok(sample::processes_of(&s, &app_id))
}

#[tauri::command]
pub async fn search(core: Shared<'_>, query: String) -> R<Vec<SearchHit>> {
    let s = latest(&core).await?;
    Ok(sample::search(&s, &query))
}

#[tauri::command]
pub async fn get_history(core: Shared<'_>, metric: String, range: String) -> R<History> {
    let core = core.inner().clone();
    blocking(move || core.with_store(|s| s.history(&metric, &range, crate::sys::now_ms()))).await?
}

#[tauri::command]
pub async fn get_history_apps(core: Shared<'_>, metric: String, from: f64, to: f64) -> R<Vec<HistoryApp>> {
    let core = core.inner().clone();
    blocking(move || core.with_store(|s| s.history_apps(&metric, from.max(0.0) as u64, to.max(0.0) as u64, crate::sys::now_ms()))).await?
}

#[tauri::command]
pub async fn get_sensors(core: Shared<'_>) -> R<Sensors> {
    let core = core.inner().clone();
    blocking(move || {
        let (temps, fans) = {
            let mut t = core.thermals.lock().unwrap();
            (t.all(), t.fans())
        };
        // slow the first time, so the sampler's lock is already released
        Sensors { temps, fans, accessories: objc2::rc::autoreleasepool(|_| crate::accessories::list()) }
    })
    .await
}

#[tauri::command]
pub async fn get_projects(core: Shared<'_>) -> R<Vec<Project>> {
    let s = latest(&core).await?;
    blocking(move || crate::projects::list(&s)).await
}

#[tauri::command]
pub async fn app_icon(app: AppHandle, core: Shared<'_>, path: String) -> R<String> {
    if let Some(hit) = core.icons.lock().unwrap().get(&path) {
        return Ok(hit.clone());
    }
    let p = path.clone();
    let url = on_main(&app, move |_| crate::icons::png(&p)).await?.ok_or("That app has no icon.")?;
    let mut cache = core.icons.lock().unwrap();
    if cache.len() >= 300 {
        cache.clear();
    }
    cache.insert(path, url.clone());
    Ok(url)
}

#[tauri::command]
pub async fn app_action(core: Shared<'_>, app_id: String, action: String) -> R<()> {
    let core = core.inner().clone();
    let action = Action::parse(&action)?;
    blocking(move || {
        let r = actions::app_action(&core.paused, &app_id, action);
        core.poke();
        r
    })
    .await?
}

#[tauri::command]
pub async fn process_action(core: Shared<'_>, pid: i32, start_time: u64, action: String) -> R<()> {
    let core = core.inner().clone();
    let action = Action::parse(&action)?;
    blocking(move || {
        let r = actions::process_action(&core.paused, pid, start_time, action);
        core.poke();
        r
    })
    .await?
}

#[tauri::command]
pub async fn get_alerts(core: Shared<'_>) -> R<Vec<Alert>> {
    core.with_store(|s| s.alerts())
}

#[tauri::command]
pub async fn clear_alerts(core: Shared<'_>) -> R<()> {
    core.with_store(|s| s.clear_alerts())
}

#[tauri::command]
pub async fn get_settings(core: Shared<'_>) -> R<Settings> {
    Ok(core.settings.read().unwrap().clone())
}

/// Makes the system match `new`. Main thread only.
pub fn apply_settings(app: &AppHandle, old: Option<&Settings>, new: &Settings) -> R<()> {
    if old.is_none_or(|o| o.show_dock_icon != new.show_dock_icon) {
        let policy = if new.show_dock_icon { tauri::ActivationPolicy::Regular } else { tauri::ActivationPolicy::Accessory };
        let _ = app.set_activation_policy(policy);
        // changing the policy can send the window behind other apps
        if old.is_some() {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_focus();
            }
        }
    }
    if old.is_none_or(|o| o.theme != new.theme) {
        app.set_theme(crate::ui::main_window::theme(&new.theme));
    }
    crate::ui::notch::set_enabled(app, new.notch_enabled);
    if old.is_some_and(|o| o.launch_at_login != new.launch_at_login) {
        let auto = app.autolaunch();
        let r = if new.launch_at_login { auto.enable() } else { auto.disable() };
        r.map_err(|e| format!("Could not change launch at login: {e}."))?;
    }
    Ok(())
}

#[tauri::command]
pub async fn set_settings(app: AppHandle, core: Shared<'_>, settings: Settings) -> R<Settings> {
    let old = core.settings.read().unwrap().clone();
    let new = settings.clone();
    let previous = old.clone();
    on_main(&app, move |app| apply_settings(&app, Some(&previous), &new)).await??;
    crate::settings::save(&core.data_dir, &settings)?;
    *core.settings.write().unwrap() = settings.clone();
    let snapshot = core.inner().clone();
    let snapshot = blocking(move || snapshot.latest()).await?;
    crate::ui::tray::refresh(&app, &settings, snapshot.as_ref().map(|s| &s.snapshot));
    let _ = app.emit("settings", &settings);
    core.poke();
    Ok(settings)
}

#[tauri::command]
pub async fn clear_history(core: Shared<'_>) -> R<()> {
    let core = core.inner().clone();
    blocking(move || {
        core.recent.lock().unwrap().clear();
        core.with_store(|s| s.clear())
    })
    .await?
}

#[tauri::command]
pub async fn history_size(core: Shared<'_>) -> R<u64> {
    core.with_store(|s| Ok(s.size()))
}

fn open_with(args: &[&str]) -> R<()> {
    std::process::Command::new("/usr/bin/open").args(args).status().ok().filter(|s| s.success()).map(drop).ok_or_else(|| "Finder could not open that.".into())
}

#[tauri::command]
pub async fn open_data_dir(core: Shared<'_>) -> R<()> {
    let dir = core.data_dir.to_string_lossy().into_owned();
    blocking(move || open_with(&[&dir])).await?
}

#[tauri::command]
pub async fn reveal(path: String) -> R<()> {
    if !path.starts_with('/') || !std::path::Path::new(&path).exists() {
        return Err("That file no longer exists.".into());
    }
    blocking(move || open_with(&["-R", &path])).await?
}

fn decode_png(data: &str) -> R<Vec<u8>> {
    let body = data.split_once("base64,").map_or(data, |(_, b)| b);
    let bytes = base64::engine::general_purpose::STANDARD.decode(body.trim()).map_err(|_| "The image data is damaged.".to_string())?;
    if !bytes.starts_with(b"\x89PNG") {
        return Err("The image is not a PNG.".into());
    }
    Ok(bytes)
}

#[tauri::command]
pub async fn copy_png(app: AppHandle, base64: String) -> R<()> {
    let bytes = decode_png(&base64)?;
    let copied = on_main(&app, move |_| {
        use objc2_app_kit::{NSPasteboard, NSPasteboardTypePNG};
        let board = NSPasteboard::generalPasteboard();
        board.clearContents();
        // SAFETY: constant pasteboard type from AppKit.
        board.setData_forType(Some(&objc2_foundation::NSData::with_bytes(&bytes)), unsafe { NSPasteboardTypePNG })
    })
    .await?;
    copied.then_some(()).ok_or_else(|| "Could not copy the image.".into())
}

/// Writes a new file in `dir`, adding a number rather than replacing anything.
fn save_new(dir: &std::path::Path, name: &str, bytes: &[u8]) -> R<std::path::PathBuf> {
    use std::io::Write;
    let clean: String = name.chars().filter(|c| !matches!(c, '/' | ':' | '\0') && !c.is_control()).take(100).collect();
    let stem = clean.trim().trim_start_matches('.').trim_end_matches(".png");
    let stem = if stem.is_empty() { "Insideout" } else { stem };
    for n in 1..1000 {
        let file = dir.join(if n == 1 { format!("{stem}.png") } else { format!("{stem} {n}.png") });
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&file) {
            Ok(mut f) => return f.write_all(bytes).map(|_| file).map_err(|e| format!("Could not save the image: {e}.")),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Could not save the image: {e}.")),
        }
    }
    Err("Too many files with that name in Downloads.".into())
}

#[tauri::command]
pub async fn save_png(base64: String, name: String) -> R<String> {
    let bytes = decode_png(&base64)?;
    blocking(move || save_new(&crate::sys::home_dir().join("Downloads"), &name, &bytes).map(|p| p.to_string_lossy().into_owned())).await?
}

#[tauri::command]
pub async fn set_view(core: Shared<'_>, page: Option<String>) -> R<()> {
    *core.view.lock().unwrap() = page;
    core.poke();
    Ok(())
}

#[tauri::command]
pub async fn open_main(app: AppHandle, page: Option<String>) -> R<()> {
    crate::ui::main_window::open(&app, page);
    Ok(())
}

#[tauri::command]
pub async fn notch_geometry(app: AppHandle) -> R<NotchGeometry> {
    on_main(&app, |_| objc2::MainThreadMarker::new().map(crate::ui::notch::geometry)).await?.ok_or_else(|| "Could not read the screen.".into())
}

#[tauri::command]
pub async fn notch_state(app: AppHandle, core: Shared<'_>, state: String, width: f64, height: f64) -> R<()> {
    if !matches!(state.as_str(), "rest" | "peek" | "open") || !width.is_finite() || !height.is_finite() {
        return Err("Unknown island state.".into());
    }
    *core.notch.lock().unwrap() = state.clone();
    on_main(&app, move |app| crate::ui::notch::set_state(&app, &state, width, height)).await?;
    core.poke();
    Ok(())
}

#[tauri::command]
pub async fn sound_state(core: Shared<'_>) -> R<insideout_sound::SoundState> {
    let core = core.inner().clone();
    blocking(move || core.sound.state()).await
}

#[tauri::command]
pub async fn sound_set(core: Shared<'_>, app_id: String, volume: f32, muted: bool) -> R<insideout_sound::SoundState> {
    let core = core.inner().clone();
    blocking(move || core.sound.set(&app_id, volume, muted)).await?
}

#[tauri::command]
pub async fn quit_app(app: AppHandle) -> R<()> {
    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("insideout-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = save_new(&dir, "../card.png", b"one").unwrap();
        let b = save_new(&dir, "../card", b"two").unwrap();
        assert_eq!(a.parent(), Some(dir.as_path()));
        assert_ne!(a, b);
        assert_eq!(std::fs::read(a).unwrap(), b"one");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
