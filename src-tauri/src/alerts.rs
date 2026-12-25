//! The five alert rules. Debouncing happens where alerts are stored.
use crate::types::{Alert, AlertSettings, Snapshot};
use std::collections::{HashMap, VecDeque};

const MINUTE: u64 = 60_000;
const PRESSURE_HOLD: u64 = 30_000;

#[derive(Clone, Copy)]
struct Slot {
    at: u64,
    cpu_secs: f64,
    secs: f64,
    disk: f64,
    net: f64,
    memory: u64,
}

struct Track {
    first: u64,
    slots: VecDeque<Slot>,
}

#[derive(Default)]
pub struct Monitor {
    apps: HashMap<String, Track>,
    last: u64,
    pressure_since: Option<u64>,
}

fn gb(v: f64) -> String {
    format!("{:.1} GB", v / 1e9)
}

impl Monitor {
    pub fn check(&mut self, s: &Snapshot, cfg: &AlertSettings) -> Vec<Alert> {
        let now = s.ts;
        let gap = now.saturating_sub(self.last);
        // after sleep the old windows no longer describe "the last N minutes"
        if self.last == 0 || gap > 5 * MINUTE {
            self.apps.clear();
            self.pressure_since = None;
        }
        let dt = if self.last == 0 { 0.0 } else { gap.min(30_000) as f64 / 1000.0 };
        self.last = now;

        let keep = [cfg.cpu.minutes, cfg.memory_growth.minutes, cfg.disk_write.minutes, cfg.network.minutes].into_iter().fold(1.0, f64::max).min(240.0);
        let keep_ms = (keep * MINUTE as f64) as u64;
        let mut out = Vec::new();
        self.apps.retain(|id, _| s.apps.iter().any(|a| &a.id == id));

        for a in &s.apps {
            let t = self.apps.entry(a.id.clone()).or_insert_with(|| Track { first: now, slots: VecDeque::new() });
            match t.slots.back_mut() {
                Some(slot) if now.saturating_sub(slot.at) < MINUTE => {
                    slot.cpu_secs += a.cpu * dt;
                    slot.secs += dt;
                    slot.disk += a.disk_write * dt;
                    slot.net += (a.net_down + a.net_up) * dt;
                    slot.memory = a.memory;
                }
                _ => t.slots.push_back(Slot { at: now, cpu_secs: a.cpu * dt, secs: dt, disk: a.disk_write * dt, net: (a.net_down + a.net_up) * dt, memory: a.memory }),
            }
            while t.slots.front().is_some_and(|x| now.saturating_sub(x.at) > keep_ms) {
                t.slots.pop_front();
            }
            let within = |minutes: f64| {
                let ms = (minutes.max(1.0) * MINUTE as f64) as u64;
                t.slots.iter().filter(move |x| now.saturating_sub(x.at) <= ms)
            };
            let age = now.saturating_sub(t.first) as f64 / MINUTE as f64;
            let alert = |rule: &str, message: String| Alert {
                id: 0,
                ts: now,
                rule: rule.into(),
                app_id: Some(a.id.clone()),
                app_name: Some(a.name.clone()),
                app_path: a.path.clone(),
                message,
            };

            let c = &cfg.cpu;
            if c.on && age >= c.minutes {
                let (sum, secs) = within(c.minutes).fold((0.0, 0.0), |acc, x| (acc.0 + x.cpu_secs, acc.1 + x.secs));
                if secs > 0.0 && sum / secs >= c.percent {
                    out.push(alert("cpu", format!("{} averaged {:.0}% of your processor over the last {:.0} minutes.", a.name, sum / secs, c.minutes)));
                }
            }
            if a.kind == "system" {
                continue;
            }
            let g = &cfg.memory_growth;
            if g.on && age >= g.minutes.min(10.0) {
                // ignore the first two minutes of an app's life, when growth is just launching
                let low = within(g.minutes).filter(|x| x.at >= t.first + 2 * MINUTE).map(|x| x.memory).min();
                if let Some(grown) = low.map(|l| a.memory.saturating_sub(l) as f64).filter(|&d| g.gb > 0.0 && d >= g.gb * 1e9) {
                    out.push(alert("memoryGrowth", format!("{} grew by {} in under {:.0} minutes and now uses {}.", a.name, gb(grown), g.minutes, gb(a.memory as f64))));
                }
            }
            let d = &cfg.disk_write;
            if d.on && d.gb > 0.0 {
                let sum: f64 = within(d.minutes).map(|x| x.disk).sum();
                if sum >= d.gb * 1e9 {
                    out.push(alert("diskWrite", format!("{} wrote {} to disk within {:.0} minutes.", a.name, gb(sum), d.minutes)));
                }
            }
            let n = &cfg.network;
            if n.on && n.gb > 0.0 {
                let sum: f64 = within(n.minutes).map(|x| x.net).sum();
                if sum >= n.gb * 1e9 {
                    out.push(alert("network", format!("{} moved {} over the network within {:.0} minutes.", a.name, gb(sum), n.minutes)));
                }
            }
        }

        if s.memory.pressure == "normal" || s.memory.pressure.is_empty() {
            self.pressure_since = None;
        } else if now.saturating_sub(*self.pressure_since.get_or_insert(now)) >= PRESSURE_HOLD && cfg.pressure.on {
            // apps are sorted by memory
            if let Some(a) = s.apps.iter().find(|a| a.kind != "system") {
                out.push(Alert {
                    id: 0,
                    ts: now,
                    rule: "pressure".into(),
                    app_id: Some(a.id.clone()),
                    app_name: Some(a.name.clone()),
                    app_path: a.path.clone(),
                    message: format!("Your Mac is short on memory. {} is using the most, {}.", a.name, gb(a.memory as f64)),
                });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::AppGroup;

    #[test]
    fn cpu_rule_needs_the_whole_window() {
        let mut m = Monitor::default();
        let mut cfg = AlertSettings::default();
        cfg.cpu.minutes = 2.0;
        let mut s = Snapshot { apps: vec![AppGroup { id: "a".into(), name: "A".into(), kind: "app", cpu: 80.0, ..Default::default() }], ..Default::default() };
        let mut fired = Vec::new();
        for i in 1..=100u64 {
            s.ts = i * 2_000;
            let out = m.check(&s, &cfg);
            if !out.is_empty() && fired.is_empty() {
                fired.push(i * 2);
            }
        }
        assert_eq!(fired, vec![122]);
    }
}
