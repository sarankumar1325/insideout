//! Temperatures, fans and system power. CPU and GPU come from the SMC (cheap, per key);
//! storage, battery and die sensors from the HID sensor services.
use crate::sys::{hid::TempReader, smc::Smc};
use crate::types::{Fan, TempSensor};

pub struct Thermals {
    smc: Option<Smc>,
    /// (SMC key, is an efficiency-core sensor)
    cpu_keys: Vec<(String, bool)>,
    gpu_keys: Vec<String>,
    mem_keys: Vec<String>,
    hid: Option<TempReader>,
}

fn mean(v: &[f64]) -> Option<f64> {
    (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
}

fn max(v: &[f64]) -> f64 {
    v.iter().copied().fold(0.0, f64::max)
}

fn plausible(v: f64) -> bool {
    v > 5.0 && v < 130.0
}

fn sensor(name: String, group: &'static str, celsius: f64) -> TempSensor {
    TempSensor { name, group, celsius: (celsius * 10.0).round() / 10.0 }
}

impl Default for Thermals {
    fn default() -> Self {
        let smc = Smc::open();
        let (mut cpu_keys, mut gpu_keys, mut mem_keys) = (Vec::new(), Vec::new(), Vec::new());
        if let Some(s) = &smc {
            // Tp = performance cores, Te = efficiency cores, Tg = GPU, Tm = memory
            let n = s.read("#KEY").unwrap_or(0.0) as u32;
            for i in 0..n {
                let Some(k) = s.key_at(i) else { continue };
                let prefix = k.get(..2).unwrap_or("").to_string();
                if !matches!(prefix.as_str(), "Tp" | "Te" | "Tg" | "Tm") || !s.read(&k).is_some_and(plausible) {
                    continue;
                }
                match prefix.as_str() {
                    "Tp" => cpu_keys.push((k, false)),
                    "Te" => cpu_keys.push((k, true)),
                    "Tg" => gpu_keys.push(k),
                    _ => mem_keys.push(k),
                }
            }
        }
        Thermals { smc, cpu_keys, gpu_keys, mem_keys, hid: None }
    }
}

impl Thermals {
    fn values<'a>(&self, keys: impl Iterator<Item = &'a String>) -> Vec<f64> {
        let Some(s) = &self.smc else { return Vec::new() };
        keys.filter_map(|k| s.read(k)).filter(|&v| plausible(v)).collect()
    }

    /// Average CPU and GPU temperature, cheap enough for every tick.
    pub fn summary(&self) -> (Option<f64>, Option<f64>) {
        (mean(&self.values(self.cpu_keys.iter().map(|k| &k.0))), mean(&self.values(self.gpu_keys.iter())))
    }

    pub fn system_watts(&self) -> Option<f64> {
        self.smc.as_ref()?.read("PSTR").filter(|&w| w > 0.0 && w < 1000.0)
    }

    pub fn fan_count(&self) -> u32 {
        self.smc.as_ref().and_then(|s| s.read("FNum")).map_or(0, |n| n as u32)
    }

    pub fn fans(&self) -> Vec<Fan> {
        let Some(s) = &self.smc else { return Vec::new() };
        (0..self.fan_count().min(8))
            .filter_map(|i| {
                Some(Fan {
                    name: format!("Fan {}", i + 1),
                    rpm: s.read(&format!("F{i}Ac"))?,
                    min: s.read(&format!("F{i}Mn")).unwrap_or(0.0),
                    max: s.read(&format!("F{i}Mx")).unwrap_or(0.0),
                })
            })
            .collect()
    }

    /// The full sensor list. The HID services are opened on first use.
    pub fn all(&mut self) -> Vec<TempSensor> {
        let mut out = Vec::new();
        let cpu = |eff: Option<bool>| self.values(self.cpu_keys.iter().filter(|k| eff.is_none_or(|e| k.1 == e)).map(|k| &k.0));
        let all = cpu(None);
        if let Some(avg) = mean(&all) {
            out.push(sensor("CPU average".into(), "CPU", avg));
            out.push(sensor("CPU hottest".into(), "CPU", max(&all)));
        }
        for (eff, label) in [(false, "CPU performance cores"), (true, "CPU efficiency cores")] {
            if let Some(avg) = mean(&cpu(Some(eff))) {
                out.push(sensor(label.into(), "CPU", avg));
            }
        }
        for (keys, label, group) in [(&self.gpu_keys, "GPU", "GPU"), (&self.mem_keys, "Memory", "Memory")] {
            let v = self.values(keys.iter());
            if let Some(avg) = mean(&v) {
                out.push(sensor(label.into(), group, avg));
                // several sensors that disagree are worth a second line
                if max(&v) - avg >= 1.0 {
                    out.push(sensor(format!("{label} hottest"), group, max(&v)));
                }
            }
        }
        if self.hid.is_none() {
            self.hid = TempReader::new();
        }
        if let Some(h) = &self.hid {
            let (mut die, mut battery, mut nand) = (Vec::new(), Vec::new(), Vec::new());
            let wanted = |i: usize| {
                let n = &h.names[i];
                n.contains("tdie") || n.contains("battery") || n.starts_with("NAND")
            };
            for (i, v) in h.read(wanted) {
                let n = &h.names[i];
                if n.contains("tdie") {
                    die.push(v);
                } else if n.contains("battery") {
                    battery.push(v);
                } else {
                    nand.push(v);
                }
            }
            if let Some(v) = mean(&battery) {
                out.push(sensor("Battery".into(), "Battery", v));
            }
            if let Some(v) = mean(&nand) {
                out.push(sensor("SSD".into(), "Storage", v));
            }
            if let Some(v) = mean(&die) {
                out.push(sensor("Chip die average".into(), "Other", v));
                out.push(sensor("Chip die hottest".into(), "Other", max(&die)));
            }
        }
        out
    }
}
