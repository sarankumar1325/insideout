# Insideout: plan

A local macOS system monitor. It adds every helper process to the app that started it, keeps 30 days of history, and lives in three places: a Dock window, a menu bar item, and an island around the camera notch.

## Shape

| Layer | Choice | Why |
|---|---|---|
| Shell | Tauri 2, system WebKit | No bundled browser |
| Sampler | Rust calling libproc, Mach, IOKit and SMC directly | No `ps`/`top` polling |
| History | SQLite, 30 days, rolled up | Small file in `~/Library/Application Support` |
| UI | Svelte 5, canvas charts | Compiles to small JS, no chart library |

## Island

1. **Rest**: exactly the notch, invisible.
2. **Peek** (hover): grows sideways to show the icon and two readings.
3. **Open** (click): springs down into a panel with readings, busiest apps and dev servers.

It is a non-activating panel, so it never steals focus. It closes on an outside click, Escape, or when the pointer leaves.

## Staying light

- The sampler slows down when nothing is visible.
- Closing the main window destroys its web view.
- Process lists are fetched only for the app you open. The snapshot carries totals.
- Costly probes (per-app network, Bluetooth batteries, ports) run only when a page needs them.

## Layout

- `src-tauri/`: Rust backend
- `src-tauri/crates/sound/`: per-app volume
- `src/`: the app's interface
- `site/`: the landing page

The contract between the first and third is `src/lib/types.ts` and `docs/CONTRACT.md`.

## Not included

License checks, update checks and analytics. The app makes no network requests.
