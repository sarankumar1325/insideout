//! Batteries of mice, keyboards and headphones.
use crate::sys::iokit;
use crate::types::Accessory;
use core_foundation::base::TCFType;
use core_foundation::string::CFString;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const BLUETOOTH_TTL: Duration = Duration::from_secs(5 * 60);

fn kind(name: &str) -> &'static str {
    let n = name.to_ascii_lowercase();
    if ["airpods", "headphone", "headset", "buds", "beats", "wh-", "wf-"].iter().any(|k| n.contains(k)) {
        "headphones"
    } else if n.contains("trackpad") {
        "trackpad"
    } else if n.contains("mouse") || n.contains("mx master") {
        "mouse"
    } else if n.contains("keyboard") || n.contains("keys") {
        "keyboard"
    } else {
        "other"
    }
}

/// HID devices publish `BatteryPercent` in the registry.
fn hid() -> Vec<Accessory> {
    let matching = core_foundation::dictionary::CFDictionary::from_CFType_pairs(&[(
        CFString::new("IOPropertyExistsMatch"),
        CFString::new("BatteryPercent").as_CFType(),
    )]);
    iokit::services_matching(matching)
        .into_iter()
        .flatten()
        .filter_map(|s| {
            let percent = s.prop("BatteryPercent").as_ref().and_then(iokit::num_i64)?;
            let name = s.prop("Product").or_else(|| s.search_up("Product")).as_ref().and_then(iokit::string)?;
            (0..=100).contains(&percent).then(|| Accessory { kind: kind(&name), name, percent: percent as f64, detail: None })
        })
        .collect()
}

fn percent(v: &serde_json::Value) -> Option<f64> {
    v.as_str()?.trim().trim_end_matches('%').parse().ok()
}

fn parse_bluetooth(json: &serde_json::Value) -> Vec<Accessory> {
    let mut out = Vec::new();
    for section in json["SPBluetoothDataType"].as_array().into_iter().flatten() {
        for device in section["device_connected"].as_array().into_iter().flatten() {
            for (name, info) in device.as_object().into_iter().flatten() {
                let get = |k: &str| percent(&info[k]);
                let (main, left, right, case) =
                    (get("device_batteryLevelMain"), get("device_batteryLevelLeft"), get("device_batteryLevelRight"), get("device_batteryLevelCase"));
                let buds: Vec<f64> = [left, right].into_iter().flatten().collect();
                let Some(level) = main.or_else(|| buds.iter().copied().reduce(f64::min)).or(case) else { continue };
                let detail: Vec<String> = [("Left", left), ("Right", right), ("Case", case)].iter().filter_map(|(l, v)| v.map(|v| format!("{l} {v:.0}%"))).collect();
                let minor = info["device_minorType"].as_str().unwrap_or("").to_ascii_lowercase();
                let k = match kind(&minor) {
                    "other" => kind(name),
                    k => k,
                };
                out.push(Accessory { name: name.clone(), kind: k, percent: level, detail: (!detail.is_empty()).then(|| detail.join(" · ")) });
            }
        }
    }
    out
}

/// `system_profiler` takes a second or more, so call this off the main thread.
fn bluetooth() -> Vec<Accessory> {
    static CACHE: Mutex<Option<(Instant, Vec<Accessory>)>> = Mutex::new(None);
    let mut cache = CACHE.lock().unwrap();
    if let Some((at, v)) = cache.as_ref() {
        if at.elapsed() < BLUETOOTH_TTL {
            return v.clone();
        }
    }
    let found = std::process::Command::new("/usr/sbin/system_profiler")
        .args(["SPBluetoothDataType", "-json"])
        .output()
        .ok()
        .and_then(|o| serde_json::from_slice(&o.stdout).ok())
        .map(|j| parse_bluetooth(&j))
        .unwrap_or_default();
    *cache = Some((Instant::now(), found.clone()));
    found
}

pub fn list() -> Vec<Accessory> {
    let mut out = hid();
    for a in bluetooth() {
        if !out.iter().any(|b| b.name == a.name) {
            out.push(a);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_headphone_levels() {
        let j = serde_json::json!({"SPBluetoothDataType":[{"device_connected":[{"AirPods Pro":{"device_batteryLevelLeft":"82%","device_batteryLevelRight":"90%","device_batteryLevelCase":"64%","device_minorType":"Headphones"}}]}]});
        let v = super::parse_bluetooth(&j);
        assert_eq!((v[0].kind, v[0].percent), ("headphones", 82.0));
        assert_eq!(v[0].detail.as_deref(), Some("Left 82% · Right 90% · Case 64%"));
    }
}
