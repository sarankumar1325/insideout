//! A single thread owns all taps and listeners. It sleeps on a channel; nothing polls.

use crate::apps::{self, Group};
use crate::hal::{self, Listener, GLOBAL, OUTPUT};
use crate::permission::{self, Permission};
use crate::tap::{self, OutputSignature, Tap};
use crate::{SoundApp, SoundState};
use objc2_core_audio::*;
use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;

pub(crate) enum Message {
    State(Sender<SoundState>),
    Set(String, f32, bool, Sender<Result<SoundState, String>>),
    Debug(Sender<Vec<(String, u64)>>),
    Changed,
    Restarted,
    Shutdown,
}

unsafe fn send(data: *mut c_void, message: Message) {
    if let Some(sender) = data.cast::<Sender<Message>>().as_ref() {
        let _ = sender.send(message);
    }
}

unsafe extern "C-unwind" fn on_change(
    _: AudioObjectID,
    _: u32,
    _: NonNull<AudioObjectPropertyAddress>,
    data: *mut c_void,
) -> i32 {
    send(data, Message::Changed);
    0
}

unsafe extern "C-unwind" fn on_restart(
    _: AudioObjectID,
    _: u32,
    _: NonNull<AudioObjectPropertyAddress>,
    data: *mut c_void,
) -> i32 {
    send(data, Message::Restarted);
    0
}

const DEVICE_PROPERTIES: [(u32, u32); 3] = [
    (kAudioDevicePropertyNominalSampleRate, GLOBAL),
    (kAudioDevicePropertyStreams, OUTPUT),
    (kAudioDevicePropertyDeviceIsAlive, GLOBAL),
];

const SYSTEM_PROPERTIES: [(u32, Listener); 3] = [
    (kAudioHardwarePropertyProcessObjectList, on_change),
    (kAudioHardwarePropertyDefaultOutputDevice, on_change),
    (kAudioHardwarePropertyServiceRestarted, on_restart),
];

/// IsRunningOutput changes are not notified on their own; IsRunning and the device list are.
const PROCESS_PROPERTIES: [(u32, u32); 3] = [
    (kAudioProcessPropertyIsRunningOutput, GLOBAL),
    (kAudioProcessPropertyIsRunning, GLOBAL),
    (kAudioProcessPropertyDevices, OUTPUT),
];

struct Setting {
    volume: f32,
    muted: bool,
}

impl Setting {
    fn gain(&self) -> f32 {
        if self.muted {
            0.0
        } else {
            self.volume / 100.0
        }
    }
}

struct Known {
    name: String,
    path: Option<String>,
}

struct Worker {
    only: Option<libc::pid_t>,
    /// Listener client data. Never freed, so a late callback is harmless.
    data: *mut c_void,
    groups: HashMap<String, Group>,
    /// Apps that have played since the engine started.
    played: HashMap<String, Known>,
    /// Non-default volumes only.
    settings: HashMap<String, Setting>,
    taps: HashMap<String, Tap>,
    watched_processes: HashSet<u32>,
    watched_device: Option<AudioObjectID>,
    error: Option<String>,
}

pub(crate) fn run(receiver: Receiver<Message>, sender: Sender<Message>, only: Option<libc::pid_t>) {
    let mut worker = Worker {
        only,
        data: Box::into_raw(Box::new(sender)).cast(),
        groups: HashMap::new(),
        played: HashMap::new(),
        settings: HashMap::new(),
        taps: HashMap::new(),
        watched_processes: HashSet::new(),
        watched_device: None,
        error: None,
    };
    hal::notify_on_own_thread();
    worker.watch_system();
    objc2::rc::autoreleasepool(|_| worker.refresh());

    let mut queue = VecDeque::new();
    loop {
        if queue.is_empty() {
            match receiver.recv() {
                Ok(m) => queue.push_back(m),
                Err(_) => break,
            }
        }
        queue.extend(receiver.try_iter());
        let Some(message) = queue.pop_front() else {
            continue;
        };
        let stop = objc2::rc::autoreleasepool(|_| match message {
            Message::State(reply) => {
                worker.refresh();
                let _ = reply.send(worker.state());
                false
            }
            Message::Set(id, volume, muted, reply) => {
                let result = worker.set(id, volume, muted);
                let _ = reply.send(result.map(|()| worker.state()));
                false
            }
            Message::Debug(reply) => {
                let _ = reply.send(
                    worker
                        .taps
                        .iter()
                        .map(|(id, t)| (id.clone(), t.calls()))
                        .collect(),
                );
                false
            }
            Message::Changed => {
                // One refresh covers a whole burst of notifications.
                queue.retain(|m| !matches!(m, Message::Changed));
                worker.refresh();
                false
            }
            Message::Restarted => {
                worker.taps.clear();
                worker.watched_processes.clear();
                worker.watched_device = None;
                worker.watch_system();
                worker.refresh();
                false
            }
            Message::Shutdown => true,
        });
        if stop {
            break;
        }
    }
    objc2::rc::autoreleasepool(|_| worker.stop());
}

impl Worker {
    fn watch_system(&self) {
        for (selector, f) in SYSTEM_PROPERTIES {
            hal::unlisten(hal::SYSTEM, selector, GLOBAL, f, self.data);
            hal::listen(hal::SYSTEM, selector, GLOBAL, f, self.data);
        }
    }

    fn watch_objects(&mut self) {
        let now: HashSet<u32> = self
            .groups
            .values()
            .flat_map(|g| g.objects.iter().copied())
            .collect();
        for (selector, scope) in PROCESS_PROPERTIES {
            for &gone in self.watched_processes.difference(&now) {
                hal::unlisten(gone, selector, scope, on_change, self.data);
            }
            for &new in now.difference(&self.watched_processes) {
                hal::listen(new, selector, scope, on_change, self.data);
            }
        }
        self.watched_processes = now;

        let device = hal::default_output();
        if device != self.watched_device {
            for (selector, scope) in DEVICE_PROPERTIES {
                if let Some(old) = self.watched_device {
                    hal::unlisten(old, selector, scope, on_change, self.data);
                }
                if let Some(new) = device {
                    hal::listen(new, selector, scope, on_change, self.data);
                }
            }
            self.watched_device = device;
        }
    }

    fn scan(&mut self) {
        self.groups = apps::scan(self.only);
        for (id, g) in &self.groups {
            if g.playing {
                self.played.insert(
                    id.clone(),
                    Known {
                        name: g.name.clone(),
                        path: g.path.clone(),
                    },
                );
            }
        }
        self.watch_objects();
    }

    /// Rescans and makes the taps match the settings.
    fn refresh(&mut self) {
        self.scan();
        let ids: Vec<String> = self
            .settings
            .keys()
            .chain(self.taps.keys())
            .cloned()
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        for id in ids {
            if let Err(first) = self.apply(&id) {
                // A newly selected device may need a moment.
                std::thread::sleep(Duration::from_millis(300));
                self.scan();
                if self.apply(&id).is_err() {
                    // Keep what is shown truthful: the app is back to its normal sound.
                    self.settings.remove(&id);
                    self.error = Some(first);
                }
            }
        }
    }

    /// Creates, updates, rebuilds or removes the tap for one app. On error there is no tap.
    fn apply(&mut self, id: &str) -> Result<(), String> {
        let Some(setting) = self.settings.get(id) else {
            self.remove_tap(id);
            return Ok(());
        };
        let gain = setting.gain();
        let objects = match self.groups.get(id) {
            Some(g) => g.objects.clone(),
            None => {
                // Not running: remember the setting for when it returns.
                self.taps.remove(id);
                return Ok(());
            }
        };
        let Some(output) = OutputSignature::current() else {
            self.taps.remove(id);
            return Err("No sound output device was found.".into());
        };
        if let Some(t) = self.taps.get(id) {
            if t.objects == objects && t.output == output && t.healthy() {
                t.set_gain(gain);
                return Ok(());
            }
        }
        // When rebuilding, start at the old gain so a muted app doesn't blip.
        let start = self.taps.remove(id).map_or(1.0, |old| old.gain());
        match permission::status() {
            Permission::Denied => {
                return Err("Allow Insideout in System Settings > Privacy & Security > Screen & System Audio Recording, then try again.".into());
            }
            Permission::NotAsked => {
                permission::request();
                return Err("macOS is asking for permission to adjust app audio. Allow it (or turn Insideout on in System Settings > Privacy & Security > Screen & System Audio Recording), then try again.".into());
            }
            Permission::Granted | Permission::Unknowable => {}
        }
        let tap = Tap::new(&objects, output, start, gain)?;
        self.taps.insert(id.to_string(), tap);
        Ok(())
    }

    /// Fades back to full volume first so the handover doesn't click.
    fn remove_tap(&mut self, id: &str) {
        if let Some(t) = self.taps.remove(id) {
            t.set_gain(1.0);
            std::thread::sleep(Duration::from_millis(40));
        }
    }

    fn set(&mut self, id: String, volume: f32, muted: bool) -> Result<(), String> {
        if !tap::supported() {
            return Err("Per-app volume needs macOS 14.2 or later.".into());
        }
        if !volume.is_finite() {
            return Err("The volume must be a number from 0 to 100.".into());
        }
        let volume = volume.clamp(0.0, 100.0);
        self.scan();
        if !self.groups.contains_key(&id)
            && !self.played.contains_key(&id)
            && !self.settings.contains_key(&id)
        {
            return Err("That app is no longer playing sound.".into());
        }
        // Remember it so it stays listed while quit or paused.
        if let Some(g) = self.groups.get(&id) {
            self.played.entry(id.clone()).or_insert_with(|| Known {
                name: g.name.clone(),
                path: g.path.clone(),
            });
        }
        if volume >= 100.0 && !muted {
            self.settings.remove(&id);
        } else {
            self.settings.insert(id.clone(), Setting { volume, muted });
        }
        match self.apply(&id) {
            Ok(()) => {
                self.error = None;
                Ok(())
            }
            Err(e) => {
                self.settings.remove(&id);
                self.taps.remove(&id);
                Err(e)
            }
        }
    }

    fn state(&self) -> SoundState {
        let ids: HashSet<&String> = self.played.keys().chain(self.settings.keys()).collect();
        let mut apps: Vec<SoundApp> = ids
            .into_iter()
            .filter_map(|id| {
                let group = self.groups.get(id);
                let (name, path) = match (group, self.played.get(id)) {
                    (Some(g), _) => (g.name.clone(), g.path.clone()),
                    (None, Some(k)) => (k.name.clone(), k.path.clone()),
                    (None, None) => return None,
                };
                let setting = self.settings.get(id);
                Some(SoundApp {
                    id: id.clone(),
                    name,
                    path,
                    playing: group.is_some_and(|g| g.playing),
                    volume: setting.map_or(100.0, |s| s.volume),
                    muted: setting.is_some_and(|s| s.muted),
                })
            })
            .collect();
        apps.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.id.cmp(&b.id))
        });
        let device = hal::default_output();
        SoundState {
            supported: tap::supported(),
            error: self.error.clone(),
            output_device: device.and_then(hal::device_name),
            master_volume: device.and_then(hal::device_volume),
            apps,
        }
    }

    fn stop(&mut self) {
        self.taps.clear();
        for (selector, f) in SYSTEM_PROPERTIES {
            hal::unlisten(hal::SYSTEM, selector, GLOBAL, f, self.data);
        }
        for &p in &self.watched_processes {
            for (selector, scope) in PROCESS_PROPERTIES {
                hal::unlisten(p, selector, scope, on_change, self.data);
            }
        }
        if let Some(d) = self.watched_device {
            for (selector, scope) in DEVICE_PROPERTIES {
                hal::unlisten(d, selector, scope, on_change, self.data);
            }
        }
    }
}
