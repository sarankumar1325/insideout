//! Shared state and the sampling loop.
use crate::actions::Paused;
use crate::alerts::Monitor;
use crate::history::Store;
use crate::sample::{nettop::NetTop, temps::Thermals, Sample, Sampler, Today};
use crate::sound_bridge::Sound;
use crate::types::{Settings, Snapshot, StaticInfo};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

const VISIBLE_EVERY: Duration = Duration::from_secs(2);
const HIDDEN_EVERY: Duration = Duration::from_secs(10);
const RECENT: usize = 120;

pub struct Core {
    pub data_dir: PathBuf,
    pub info: StaticInfo,
    pub settings: RwLock<Settings>,
    pub store: Mutex<Option<Store>>,
    latest: Mutex<Option<Arc<Sample>>>,
    ready: Condvar,
    pub recent: Mutex<VecDeque<Snapshot>>,
    poked: Mutex<bool>,
    poke: Condvar,
    /// page on screen in the main window
    pub view: Mutex<Option<String>>,
    /// "rest", "peek" or "open"
    pub notch: Mutex<String>,
    pub pending_page: Mutex<Option<String>>,
    pub paused: Paused,
    pub thermals: Arc<Mutex<Thermals>>,
    pub sound: Sound,
    pub icons: Mutex<HashMap<String, String>>,
    pub quitting: AtomicBool,
}

impl Core {
    pub fn new(data_dir: PathBuf) -> Core {
        let _ = std::fs::create_dir_all(&data_dir);
        let thermals = Arc::new(Mutex::new(Thermals::default()));
        let has_fans = thermals.lock().unwrap().fan_count() > 0;
        let store = Store::open(&data_dir).map_err(|e| eprintln!("{e}")).ok();
        Core {
            info: crate::info::static_info(&data_dir, has_fans),
            settings: RwLock::new(crate::settings::load(&data_dir)),
            store: Mutex::new(store),
            latest: Mutex::default(),
            ready: Condvar::new(),
            recent: Mutex::default(),
            poked: Mutex::new(false),
            poke: Condvar::new(),
            view: Mutex::default(),
            notch: Mutex::new("rest".into()),
            pending_page: Mutex::default(),
            paused: Paused::open(&data_dir),
            thermals,
            sound: Sound::default(),
            icons: Mutex::default(),
            quitting: AtomicBool::new(false),
            data_dir,
        }
    }

    /// Latest sample, waiting only if the first one is not ready yet. Not for the main thread.
    pub fn latest(&self) -> Option<Arc<Sample>> {
        let guard = self.latest.lock().unwrap();
        let (guard, _) = self.ready.wait_timeout_while(guard, Duration::from_secs(10), |s| s.is_none()).unwrap();
        guard.clone()
    }

    /// Makes the sampler reconsider its cadence now.
    pub fn poke(&self) {
        *self.poked.lock().unwrap() = true;
        self.poke.notify_all();
    }

    pub fn with_store<T>(&self, f: impl FnOnce(&mut Store) -> Result<T, String>) -> Result<T, String> {
        let mut g = self.store.lock().unwrap();
        f(g.as_mut().ok_or("History is unavailable because its database could not be opened.")?)
    }

    pub fn save_today(store: &Store, t: Today) {
        store.set_kv("today", &format!("{},{},{}", t.day, t.down, t.up));
    }

    fn load_today(store: &Store) -> Option<Today> {
        let v = store.get_kv("today")?;
        let mut it = v.split(',').map(|x| x.parse::<u64>());
        Some(Today { day: it.next()?.ok()? as u32, down: it.next()?.ok()?, up: it.next()?.ok()? })
    }

    /// Writes what is still in memory and releases everything we hold on to.
    pub fn shutdown(&self) {
        if self.quitting.swap(true, Ordering::SeqCst) {
            return;
        }
        self.paused.resume_all();
        if let Some(s) = self.store.lock().unwrap().as_mut() {
            if let Some(sample) = self.latest.lock().unwrap().as_ref() {
                let n = &sample.snapshot.network;
                Core::save_today(s, Today { day: crate::sample::local_day(sample.snapshot.ts), down: n.today_down, up: n.today_up });
            }
            if let Err(e) = s.flush() {
                eprintln!("{e}");
            }
        }
        self.sound.shutdown();
    }
}

/// The page clears `view` when macOS reports the window as fully covered.
fn main_visible(app: &AppHandle, core: &Core) -> bool {
    core.view.lock().unwrap().is_some()
        && app.get_webview_window("main").is_some_and(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false))
}

fn run(app: AppHandle, core: Arc<Core>) {
    let nettop = NetTop::start();
    let mut sampler = Sampler::new(core.thermals.clone(), Some(nettop.clone()));
    if let Some(t) = core.store.lock().unwrap().as_ref().and_then(Core::load_today) {
        sampler.today = t;
    }
    let mut monitor = Monitor::default();
    let mut today_saved = Instant::now();
    // rates need two readings
    sampler.tick(&core.paused.app_ids());
    std::thread::sleep(Duration::from_millis(500));

    loop {
        let at = Instant::now();
        let sample = Arc::new(objc2::rc::autoreleasepool(|_| sampler.tick(&core.paused.app_ids())));
        *core.latest.lock().unwrap() = Some(sample.clone());
        core.ready.notify_all();
        {
            let mut recent = core.recent.lock().unwrap();
            if recent.len() == RECENT {
                recent.pop_front();
            }
            let s = &sample.snapshot;
            recent.push_back(clone_without_apps(s));
        }
        if core.quitting.load(Ordering::SeqCst) {
            return;
        }

        let settings = core.settings.read().unwrap().clone();
        let fired = monitor.check(&sample.snapshot, &settings.alerts);
        let mut new_alerts = Vec::new();
        if let Some(store) = core.store.lock().unwrap().as_mut() {
            store.record(&sample);
            if today_saved.elapsed() >= Duration::from_secs(60) {
                Core::save_today(store, sampler.today);
                today_saved = Instant::now();
            }
            new_alerts.extend(fired.into_iter().filter_map(|a| store.add_alert(a)));
        }
        for a in new_alerts {
            let _ = app.notification().builder().title("Insideout").body(&a.message).show();
            let _ = app.emit("alert", &a);
        }
        crate::ui::tray::refresh(&app, &settings, Some(&sample.snapshot));

        let notch_open = *core.notch.lock().unwrap() != "rest";
        // a window that is not showing is not sent anything, so it does not redraw
        if main_visible(&app, &core) {
            let _ = app.emit_to("main", "snapshot", &sample.snapshot);
        }
        if notch_open {
            let _ = app.emit_to("notch", "snapshot", &sample.snapshot);
        }

        // sleep until the next tick is due; a poke re-evaluates how soon that is
        loop {
            let notch_open = *core.notch.lock().unwrap() != "rest";
            let visible = notch_open || main_visible(&app, &core);
            let network_page = visible && core.view.lock().unwrap().as_deref() == Some("network");
            nettop.set_fast(notch_open || network_page);
            let due = at + if visible { VISIBLE_EVERY } else { HIDDEN_EVERY };
            let Some(wait) = due.checked_duration_since(Instant::now()) else { break };
            let guard = core.poked.lock().unwrap();
            let (mut guard, timeout) = core.poke.wait_timeout_while(guard, wait, |p| !*p).unwrap();
            *guard = false;
            drop(guard);
            if core.quitting.load(Ordering::SeqCst) {
                return;
            }
            if timeout.timed_out() {
                break;
            }
        }
    }
}

fn clone_without_apps(s: &Snapshot) -> Snapshot {
    Snapshot {
        ts: s.ts,
        uptime_sec: s.uptime_sec,
        cpu: s.cpu.clone(),
        memory: s.memory.clone(),
        disk: s.disk.clone(),
        network: s.network.clone(),
        gpu: s.gpu.clone(),
        energy: s.energy.clone(),
        thermal: s.thermal.clone(),
        apps: Vec::new(),
    }
}

pub fn start(app: AppHandle, core: Arc<Core>) {
    let _ = std::thread::Builder::new().name("sampler".into()).spawn(move || run(app, core));
}
