//! Per-app volume. The engine is created on first use and its calls can take seconds,
//! so callers run these on a blocking thread.
use insideout_sound::{SoundEngine, SoundState};
use std::sync::OnceLock;

#[derive(Default)]
pub struct Sound(OnceLock<SoundEngine>);

impl Sound {
    fn engine(&self) -> &SoundEngine {
        self.0.get_or_init(SoundEngine::new)
    }

    pub fn state(&self) -> SoundState {
        self.engine().state()
    }

    pub fn set(&self, app_id: &str, volume: f32, muted: bool) -> Result<SoundState, String> {
        self.engine().set(app_id, volume.clamp(0.0, 100.0), muted)
    }

    /// Releases audio taps. Does nothing if sound was never used.
    pub fn shutdown(&self) {
        if let Some(e) = self.0.get() {
            e.shutdown();
        }
    }
}
