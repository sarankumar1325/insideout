# Backend contract

Types live in `src/lib/types.ts`; Rust must serialise to them exactly (camelCase, no missing keys).
Tauri command args are camelCase from JS. Commands return `Result<T, String>`; the error string is shown to the user, so write it as a plain sentence.

## Commands

| Command | Args | Returns |
|---|---|---|
| `get_static` | | `StaticInfo` |
| `get_snapshot` | | `Snapshot` (latest, never blocks on a full sample after the first) |
| `get_recent` | | `Snapshot[]` with `apps: []`, up to last 120 ticks, oldest first (seeds live charts) |
| `get_processes` | `appId` | `ProcessInfo[]` |
| `search` | `query` | `SearchHit[]` max 40; matches process name, app name or exact pid |
| `get_history` | `metric, range` | `History`, at most ~360 points |
| `get_history_apps` | `metric, from, to` | `HistoryApp[]` top 8 by average within the window |
| `get_sensors` | | `Sensors` |
| `get_projects` | | `Project[]` |
| `app_icon` | `path` | `string` data URL, 64px PNG, cached |
| `app_action` | `appId, action` | `()` |
| `process_action` | `pid, startTime, action` | `()`; refuse if startTime differs |
| `get_alerts` / `clear_alerts` | | `Alert[]` newest first, max 50 / `()` |
| `get_settings` / `set_settings` | `settings` | `Settings` (after applying) |
| `clear_history` | | `()` |
| `history_size` | | `number` bytes |
| `open_data_dir` | | `()` |
| `reveal` | `path` | `()` Finder |
| `copy_png` / `save_png` | `base64` / `base64, name` | `()` / `string` saved path, in ~/Downloads, never overwriting |
| `set_view` | `page: Page or null` | `()` tells the sampler which page is on screen in the main window |
| `open_main` | `page: Page or null` | `()` creates/shows/focuses main window, then emits `navigate` |
| `notch_geometry` | | `NotchGeometry` |
| `notch_state` | `state, width, height` | `()` resizes the panel, top-centred on the notch |
| `sound_state` / `sound_set` | / `appId, volume, muted` | `SoundState` |
| `quit_app` | | `()` |

## Events (backend to frontend)

| Event | Payload | When |
|---|---|---|
| `snapshot` | `Snapshot` | every tick while a window is visible or the notch is peeking/open |
| `navigate` | `Page` | after `open_main(page)` |
| `settings` | `Settings` | after any change |
| `alert` | `Alert` | rule fired |
| `notch:hover` | `boolean` | native pointer enter/leave of the notch window |
| `notch:toggle` | `null` | tray icon clicked |
| `notch:dismiss` | `null` | mouse down outside the panel while open |

## Windows

- `main`: `index.html`, 1120x740, min 860x560, hidden title bar with overlay traffic lights at (18, 20), created hidden and shown when JS calls `open_main(null)` after first paint or after 1.5s at the latest. Closing destroys the webview; the app keeps running. Dock click reopens it.
- `notch`: `notch.html`, transparent, no shadow, non-activating NSPanel above the menu bar, on all Spaces and over full screen apps, never in the window cycle.

## Cadence

2s while anything is visible, 1s never needed; 10s when nothing is visible (history still recorded).
