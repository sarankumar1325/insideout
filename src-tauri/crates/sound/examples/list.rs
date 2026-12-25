//! Prints the current sound state. Taps nothing and never prompts.

fn main() {
    let engine = insideout_sound::SoundEngine::new();
    println!("permission: {:?}", insideout_sound::SoundEngine::permission());
    println!("{:#?}", engine.state());
}
