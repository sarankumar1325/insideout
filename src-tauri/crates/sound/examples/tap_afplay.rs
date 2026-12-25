//! Taps only an `afplay` spawned here, playing a quiet generated tone.
//! The engine is restricted to that pid, so no other app can be affected.
//! Pass `--prompt` to let macOS ask for permission if it hasn't been answered yet.

use insideout_sound::{Permission, SoundEngine};
use std::io::Write;
use std::process::{Child, Command};
use std::thread::sleep;
use std::time::Duration;

fn write_tone(path: &std::path::Path) -> std::io::Result<()> {
    const RATE: u32 = 48_000;
    const SECONDS: u32 = 8;
    let data_len = RATE * SECONDS * 2;
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + data_len).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?; // PCM
    f.write_all(&1u16.to_le_bytes())?; // mono
    f.write_all(&RATE.to_le_bytes())?;
    f.write_all(&(RATE * 2).to_le_bytes())?;
    f.write_all(&2u16.to_le_bytes())?;
    f.write_all(&16u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&data_len.to_le_bytes())?;
    for i in 0..RATE * SECONDS {
        let t = f64::from(i) / f64::from(RATE);
        let sample = (t * 440.0 * std::f64::consts::TAU).sin() * 300.0; // about -40 dBFS
        f.write_all(&(sample as i16).to_le_bytes())?;
    }
    f.flush()
}

struct Kill(Child);

impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let tone = std::env::temp_dir().join(format!("insideout-tone-{}.wav", std::process::id()));
    write_tone(&tone)?;
    let child = Kill(Command::new("/usr/bin/afplay").arg(&tone).spawn()?);
    let engine = SoundEngine::restricted_to(child.0.id());
    sleep(Duration::from_millis(800));

    let state = engine.state();
    println!("apps: {:?}", state.apps);
    let permission = SoundEngine::permission();
    println!("permission: {permission:?}");
    let prompt = std::env::args().any(|a| a == "--prompt");
    if permission != Permission::Granted && !prompt {
        println!("Not granted, so the tap is NOT tested. Re-run with --prompt to be asked.");
        let _ = std::fs::remove_file(tone);
        return Ok(());
    }
    let result = (|| -> Result<(), String> {
        let id = state.apps.first().ok_or("afplay did not show up")?.id.clone();
        for (volume, muted) in [(40.0, false), (40.0, true), (70.0, false), (100.0, false)] {
            let after = engine.set(&id, volume, muted)?;
            sleep(Duration::from_millis(800));
            println!(
                "set {volume} muted={muted}: apps {:?}, taps {:?}",
                after.apps,
                engine.active_taps()
            );
        }
        Ok(())
    })();
    if let Err(e) = result {
        println!("FAILED: {e}");
    }
    engine.shutdown();
    let _ = std::fs::remove_file(tone);
    Ok(())
}
