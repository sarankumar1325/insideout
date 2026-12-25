<p align="center"><img src="docs/images/icon.png" width="96" alt="Insideout icon"></p>
<h1 align="center">Insideout</h1>
<p align="center">See which app is slowing down your Mac, from the notch.<br>Free, open source and built in Rust.</p>
<p align="center"><a href="https://sarankumar1325.github.io/insideout/">Website and live demo</a> · <a href="#install">Install</a> · <a href="#features">Features</a> · <a href="#contributing">Contributing</a></p>

![The Insideout island open under a MacBook notch, over the main window](docs/images/hero.png)

One browser can be dozens of processes. Insideout counts each one toward the app that launched it, so you get one row and one total for each app. Move your pointer to the notch for a quick look, click to open the island, or use the full window for 30 days of history.

The images here show the real interface with sample data.

## Why use it

- **You get an answer, not a process list.** Totals are per app for CPU, memory, disk, network, GPU and energy.
- **It stays out of the way.** At rest the island is exactly the size of the notch, and opening it does not take focus from the app you are using.
- **You can look back.** 30 days of readings, so you can check what was busy at a moment that has already passed.
- **It is light.** See the numbers below.
- **It is private.** No account, no analytics and no network requests. History stays in a small database on your Mac.

## Lightweight, and built in Rust

| | Measured |
|---|---|
| App size | 6.9 MB |
| CPU with the window closed | about 0.7% of one core |
| Memory, including the macOS web view | about 145 MB |

Measured on a MacBook Air with M5 in December 2026. With the window open it uses more, because it is drawing live charts.

- The sampler is Rust and takes most readings straight from the macOS kernel through libproc, Mach and IOKit. Per-app network comes from `nettop` and accessory batteries from `system_profiler`, both part of macOS.
- It samples every 2 seconds while something is on screen and every 10 seconds when nothing is.
- Closing the window destroys its web view, and a window that is not showing is sent nothing to draw.
- [Tauri](https://tauri.app) uses the web view already in macOS, so no browser is bundled.

## Features

### One total for each app
Open an app's row to see every process inside it.

![The Memory page with Web Browser opened to show its processes](docs/images/memory.png)

### 30 days of history
Switch between live, 12 hours, 24 hours, 7 days and 30 days. Point at the chart to see what was busiest at that moment.

![The CPU page with seven days of history and the pointer on a spike](docs/images/history.png)

### Dev servers by project
Ports, memory and which servers are idle, grouped by folder. Stop one, or just the idle ones.

![The Projects page with four project folders](docs/images/projects.png)

### Sensors
Temperatures by part, fan speed, and the charge left in headphones and mice.

![The Sensors page with a temperature chart](docs/images/sensors.png)

### And
- Menu bar figures and a Dock window
- Search any process by name or ID and find the app it belongs to
- Alerts for high CPU, growing memory, heavy disk writes, network use and memory pressure
- Quit, force quit, restart or pause an app, after a confirmation
- Volume for each app. This is new and has had little testing with real sound
- A share card with your readings and no app names
- Light and dark

## Install

There is no download. macOS warns about apps that are not signed with a paid Apple Developer license, and this project does not have one. Instead, you get the code, build it on your own Mac and use that copy. It opens like any other app, and the first build takes a few minutes.

You need a Mac with Apple silicon on macOS 15 or later, plus:

- [Rust](https://rustup.rs) 1.92 or later
- [Node](https://nodejs.org) and [pnpm](https://pnpm.io)
- Apple's Command Line Tools: `xcode-select --install`

```bash
git clone https://github.com/sarankumar1325/insideout
cd insideout
pnpm install
pnpm app
cp -R src-tauri/target/release/bundle/macos/Insideout.app /Applications/
open /Applications/Insideout.app
```

To update, quit Insideout, run `git pull`, delete the copy in Applications, then build and copy it again.

It has mainly been used on an M5 MacBook Air, so reports from other Macs are welcome.

## Development

```bash
pnpm tauri dev    # the app, with live reload
pnpm dev          # only the interface, in a browser, with sample data
pnpm check        # type checks
(cd src-tauri && cargo test)
(cd src-tauri/crates/sound && cargo test)
```

| Folder | What is in it |
|---|---|
| `src-tauri/` | Rust: sampling, history, alerts, the notch window and menu bar |
| `src-tauri/crates/sound/` | Per-app volume |
| `src/` | The interface, in Svelte |
| `site/` | The landing page, made with Bun and Vite |

To work on the landing page, run `bun install` in `site/`, then `pnpm site` from the root. A push to `main` publishes it.

[PLAN.md](PLAN.md) explains the design, and [docs/CONTRACT.md](docs/CONTRACT.md) covers how the interface talks to Rust.

## Contributing

Issues and pull requests are welcome. For a bug, include your Mac model and macOS version.

Maintained by [@sarankumar1325](https://github.com/sarankumar1325) and [@swsarancodes](https://github.com/swsarancodes).

## License

[MIT](LICENSE). Not affiliated with Apple.
