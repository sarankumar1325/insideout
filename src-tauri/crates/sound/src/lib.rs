//! Per-app volume and mute on macOS, using Core Audio process taps (macOS 14.2+).
//!
//! An app is only tapped while its volume differs from 100 or it is muted. Audio is passed straight
//! from the tap to the output device with a gain; nothing is recorded or stored.
//! The host app's Info.plist needs `NSAudioCaptureUsageDescription`.

mod apps;
mod hal;
mod mix;
mod permission;
mod tap;
mod worker;

pub use permission::Permission;

use serde::Serialize;
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::thread::JoinHandle;
use worker::Message;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundApp {
    pub id: String,
    pub name: String,
    pub path: Option<String>,
    pub playing: bool,
    /// 0..100
    pub volume: f32,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundState {
    pub supported: bool,
    pub error: Option<String>,
    pub output_device: Option<String>,
    /// 0..100
    pub master_volume: Option<f32>,
    pub apps: Vec<SoundApp>,
}

struct Running {
    sender: Sender<Message>,
    thread: JoinHandle<()>,
}

pub struct SoundEngine {
    running: Mutex<Option<Running>>,
}

const STOPPED: &str = "Sound controls are not running.";

impl SoundEngine {
    /// Cheap, and never asks for permission.
    pub fn new() -> Self {
        Self::start(None)
    }

    /// An engine that sees only one process. For testing against a process you spawned.
    #[doc(hidden)]
    pub fn restricted_to(pid: u32) -> Self {
        Self::start(Some(pid as i32))
    }

    /// Current permission, without prompting. For diagnostics.
    #[doc(hidden)]
    pub fn permission() -> Permission {
        permission::status()
    }

    fn start(only: Option<i32>) -> Self {
        let (sender, receiver) = channel();
        let for_listeners = sender.clone();
        let thread = std::thread::Builder::new()
            .name("insideout-sound".into())
            .spawn(move || worker::run(receiver, for_listeners, only))
            .ok();
        Self {
            running: Mutex::new(thread.map(|thread| Running { sender, thread })),
        }
    }

    fn ask<T>(&self, message: impl FnOnce(Sender<T>) -> Message) -> Option<T> {
        let (reply, answer) = channel();
        {
            let running = self.running.lock().unwrap_or_else(|e| e.into_inner());
            running.as_ref()?.sender.send(message(reply)).ok()?;
        }
        answer.recv().ok()
    }

    pub fn state(&self) -> SoundState {
        self.ask(Message::State).unwrap_or_else(|| SoundState {
            supported: false,
            error: Some(STOPPED.into()),
            output_device: None,
            master_volume: None,
            apps: Vec::new(),
        })
    }

    /// Sets an app's volume (0..100) and mute. 100 and unmuted leaves its audio untouched.
    pub fn set(&self, app_id: &str, volume: f32, muted: bool) -> Result<SoundState, String> {
        self.ask(|reply| Message::Set(app_id.to_string(), volume, muted, reply))
            .unwrap_or_else(|| Err(STOPPED.into()))
    }

    /// (app id, audio callbacks so far) for each live tap. For diagnostics.
    #[doc(hidden)]
    pub fn active_taps(&self) -> Vec<(String, u64)> {
        self.ask(Message::Debug).unwrap_or_default()
    }

    /// Removes every tap, returning all apps to their normal sound.
    pub fn shutdown(&self) {
        let running = self.running.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(r) = running {
            let _ = r.sender.send(Message::Shutdown);
            let _ = r.thread.join();
        }
    }
}

impl Default for SoundEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for SoundEngine {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn send_sync<T: Send + Sync>() {}

    #[test]
    fn serialises_like_the_typescript_types() {
        send_sync::<SoundEngine>();
        let state = SoundState {
            supported: true,
            error: None,
            output_device: Some("Speakers".into()),
            master_volume: Some(50.0),
            apps: vec![SoundApp {
                id: "tool:x".into(),
                name: "x".into(),
                path: None,
                playing: true,
                volume: 100.0,
                muted: false,
            }],
        };
        assert_eq!(
            serde_json::to_string(&state).unwrap(),
            r#"{"supported":true,"error":null,"outputDevice":"Speakers","masterVolume":50.0,"apps":[{"id":"tool:x","name":"x","path":null,"playing":true,"volume":100.0,"muted":false}]}"#
        );
    }
}
