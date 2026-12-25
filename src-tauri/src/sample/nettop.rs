//! Per-process network rates from one-shot `nettop` runs on their own thread.
//! Each run costs about 60 ms of CPU, so it is frequent only while someone is looking.
use std::collections::HashMap;
use std::process::Command;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

const FAST: Duration = Duration::from_secs(5);
const SLOW: Duration = Duration::from_secs(60);

type Counters = HashMap<i32, (u64, u64)>;

#[derive(Default)]
struct State {
    fast: bool,
    rates: HashMap<i32, (f64, f64)>,
}

#[derive(Clone, Default)]
pub struct NetTop(Arc<(Mutex<State>, Condvar)>);

fn parse(text: &str) -> Counters {
    text.lines()
        .filter_map(|l| {
            let mut f = l.trim_end_matches(',').rsplitn(3, ',');
            let out: u64 = f.next()?.parse().ok()?;
            let inn: u64 = f.next()?.parse().ok()?;
            let pid: i32 = f.next()?.rsplit('.').next()?.parse().ok()?;
            Some((pid, (inn, out)))
        })
        .collect()
}

fn run() -> Option<Counters> {
    let out = Command::new("/usr/bin/nettop").args(["-P", "-L", "1", "-n", "-x", "-t", "external", "-J", "bytes_in,bytes_out"]).output().ok()?;
    out.status.success().then(|| parse(&String::from_utf8_lossy(&out.stdout)))
}

impl NetTop {
    pub fn start() -> NetTop {
        let me = NetTop::default();
        let shared = me.0.clone();
        let _ = std::thread::Builder::new().name("nettop".into()).spawn(move || {
            let mut prev: Option<(Instant, Counters)> = None;
            loop {
                if let Some(now_map) = run() {
                    let now = Instant::now();
                    if let Some((at, old)) = &prev {
                        let dt = now.duration_since(*at).as_secs_f64().max(0.5);
                        let rates = now_map
                            .iter()
                            .filter_map(|(pid, (i, o))| {
                                let (pi, po) = old.get(pid)?;
                                let r = (i.saturating_sub(*pi) as f64 / dt, o.saturating_sub(*po) as f64 / dt);
                                (r.0 > 0.0 || r.1 > 0.0).then_some((*pid, r))
                            })
                            .collect();
                        shared.0.lock().unwrap().rates = rates;
                    }
                    prev = Some((now, now_map));
                }
                let (lock, cv) = &*shared;
                let guard = lock.lock().unwrap();
                let was_fast = guard.fast;
                let wait = if was_fast { FAST } else { SLOW };
                // wake early when someone starts looking
                drop(cv.wait_timeout_while(guard, wait, |s| was_fast || !s.fast));
            }
        });
        me
    }

    pub fn set_fast(&self, fast: bool) {
        let mut s = self.0 .0.lock().unwrap();
        if s.fast != fast {
            s.fast = fast;
            self.0 .1.notify_all();
        }
    }

    pub fn rates(&self) -> HashMap<i32, (f64, f64)> {
        self.0 .0.lock().unwrap().rates.clone()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_nettop_csv() {
        let m = super::parse(",bytes_in,bytes_out,\nmDNSResponder.664,100,200,\nGoogle Chrome H.99,5,6,\n");
        assert_eq!(m[&664], (100, 200));
        assert_eq!(m[&99], (5, 6));
        assert_eq!(m.len(), 2);
    }
}
