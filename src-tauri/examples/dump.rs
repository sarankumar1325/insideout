//! Prints one Snapshot, Sensors and Projects as JSON, to compare with system tools.
//! `cargo run --release --example dump [seconds] [--full]`
use insideout_lib::sample::{self, nettop::NetTop, temps::Thermals, Sampler};
use insideout_lib::types::Sensors;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn cpu_seconds() -> f64 {
    // SAFETY: getrusage fills the struct.
    unsafe {
        let mut u: libc::rusage = std::mem::zeroed();
        libc::getrusage(libc::RUSAGE_SELF, &mut u);
        let s = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 / 1e6;
        s(u.ru_utime) + s(u.ru_stime)
    }
}

fn footprint_mb() -> f64 {
    insideout_lib::sys::proc::rusage(std::process::id() as i32).map_or(0.0, |u| u.footprint as f64 / 1048576.0)
}

/// Repeats everything that talks to CoreFoundation and IOKit; memory should level off.
fn soak() {
    let thermals = Arc::new(Mutex::new(Thermals::default()));
    let mut sampler = Sampler::new(thermals.clone(), None);
    let none = HashSet::new();
    for round in 1..=10 {
        for i in 0..300 {
            let s = objc2::rc::autoreleasepool(|_| sampler.tick(&none));
            if i % 20 == 0 {
                objc2::rc::autoreleasepool(|_| {
                    thermals.lock().unwrap().all();
                    insideout_lib::projects::list(&s);
                    sample::devices::volume_space();
                    insideout_lib::info::static_info(&std::env::temp_dir(), false);
                });
            }
        }
        eprintln!("after {} ticks: {:.1} MB", round * 300, footprint_mb());
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--soak") {
        return soak();
    }
    let seconds: f64 = args.iter().find_map(|a| a.parse().ok()).unwrap_or(2.0);
    let thermals = Arc::new(Mutex::new(Thermals::default()));
    let nettop = NetTop::start();
    nettop.set_fast(true);
    let mut sampler = Sampler::new(thermals.clone(), Some(nettop));
    let none = HashSet::new();
    sampler.tick(&none);
    std::thread::sleep(Duration::from_secs_f64(seconds));
    let s = sample::Sampler::tick(&mut sampler, &none);

    let (mut buf, mut net) = (Vec::new(), Default::default());
    sample::devices::net_bytes(&mut buf, &mut net);
    eprintln!("interface byte counters (index, (in, out)): {net:?}");
    for (label, key) in [("cpu", 0), ("memory", 1), ("gpu", 2)] {
        let mut rows: Vec<_> = s.procs.iter().collect();
        let val = |p: &sample::ProcRow| match key {
            0 => p.cpu * s.snapshot.cpu.cores.len() as f64,
            1 => p.memory as f64 / 1048576.0,
            _ => p.gpu,
        };
        rows.sort_by(|a, b| val(b).total_cmp(&val(a)));
        for p in rows.iter().take(6) {
            eprintln!("top {label}: pid {} {} = {:.1} ({})", p.pid, p.ident.name, val(p), p.ident.meta.name);
        }
    }

    eprintln!("gpu: device {:.0}%, sum of processes {:.1}%", s.snapshot.gpu.usage, s.procs.iter().map(|p| p.gpu).sum::<f64>());

    let (cpu0, t0) = (cpu_seconds(), Instant::now());
    for _ in 0..50 {
        sampler.tick(&none);
    }
    let per_tick = (cpu_seconds() - cpu0) / 50.0;
    eprintln!("one tick: {:.2} ms CPU, {:.2} ms wall", per_tick * 1000.0, t0.elapsed().as_secs_f64() * 20.0);

    let mut snapshot = s.snapshot.clone();
    if !args.iter().any(|a| a == "--full") {
        snapshot.apps.truncate(14);
    }
    let sensors = {
        let mut t = thermals.lock().unwrap();
        Sensors { temps: t.all(), fans: t.fans(), accessories: insideout_lib::accessories::list() }
    };
    let data = std::env::temp_dir();
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "static": insideout_lib::info::static_info(&data, !sensors.fans.is_empty()),
            "snapshot": snapshot,
            "sensors": sensors,
            "projects": insideout_lib::projects::list(&s),
        }))
        .unwrap()
    );
}
