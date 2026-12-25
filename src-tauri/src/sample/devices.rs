//! Machine-wide readings: disk, network, GPU, battery.
use crate::sys::iokit::{self, IoObj};
use crate::types::Battery;
use core_foundation::array::{CFArray, CFArrayGetTypeID};
use core_foundation::base::{CFGetTypeID, CFType, TCFType};
use core_foundation::string::{CFString, CFStringRef};
use std::collections::HashMap;

/// Cumulative bytes (read, written) of physical block devices. Disk images are skipped.
pub fn disk_bytes() -> (u64, u64) {
    let (mut r, mut w) = (0, 0);
    for drv in iokit::services("IOBlockStorageDriver").into_iter().flatten() {
        let virtual_dev = drv
            .search_up("Protocol Characteristics")
            .as_ref()
            .and_then(iokit::as_dict)
            .and_then(|d| iokit::dict_get(&d, "Physical Interconnect"))
            .as_ref()
            .and_then(iokit::string)
            .is_some_and(|s| s == "Virtual Interface");
        if virtual_dev {
            continue;
        }
        if let Some(d) = drv.prop("Statistics").as_ref().and_then(iokit::as_dict) {
            r += iokit::dict_i64(&d, "Bytes (Read)").unwrap_or(0) as u64;
            w += iokit::dict_i64(&d, "Bytes (Write)").unwrap_or(0) as u64;
        }
    }
    (r, w)
}

/// (total, available) bytes on the startup volume, counting space macOS can purge.
pub fn volume_space() -> (u64, u64) {
    use objc2_foundation::{NSArray, NSNumber, NSString, NSURL, NSURLVolumeAvailableCapacityForImportantUsageKey, NSURLVolumeTotalCapacityKey};
    objc2::rc::autoreleasepool(|_| {
        let url = NSURL::fileURLWithPath(&NSString::from_str("/"));
        // SAFETY: constant keys exported by Foundation.
        let (total_key, free_key) = unsafe { (NSURLVolumeTotalCapacityKey, NSURLVolumeAvailableCapacityForImportantUsageKey) };
        let keys = NSArray::from_slice(&[total_key, free_key]);
        let Ok(values) = url.resourceValuesForKeys_error(&keys) else { return (0, 0) };
        let get = |k: &NSString| values.objectForKey(k).and_then(|v| v.downcast::<NSNumber>().ok()).map_or(0, |n| n.unsignedLongLongValue());
        (get(total_key), get(free_key))
    })
}

/// Cumulative (received, sent) per physical interface. Tunnels, bridges and loopback are
/// skipped because their traffic also passes through a physical interface.
pub fn net_bytes(buf: &mut Vec<u8>, out: &mut HashMap<u16, (u64, u64)>) {
    out.clear();
    let mut mib = [libc::CTL_NET, libc::PF_ROUTE, 0, 0, libc::NET_RT_IFLIST2, 0];
    if !crate::sys::sysctl_mib(&mut mib, buf) {
        return;
    }
    let mut off = 0;
    while off + 4 <= buf.len() {
        let len = u16::from_ne_bytes([buf[off], buf[off + 1]]) as usize;
        if len == 0 || off + len > buf.len() {
            break;
        }
        if buf[off + 3] as i32 == libc::RTM_IFINFO2 && len >= std::mem::size_of::<libc::if_msghdr2>() {
            // SAFETY: length checked; the record may be unaligned.
            let h: libc::if_msghdr2 = unsafe { std::ptr::read_unaligned(buf[off..].as_ptr() as *const _) };
            let mut name = [0i8; libc::IF_NAMESIZE];
            // SAFETY: buffer is IF_NAMESIZE long.
            let ok = unsafe { !libc::if_indextoname(h.ifm_index as u32, name.as_mut_ptr()).is_null() };
            let is = |p: &str| ok && p.bytes().enumerate().all(|(i, c)| name[i] as u8 == c);
            if is("en") || is("pdp_ip") {
                out.insert(h.ifm_index, (h.ifm_data.ifi_ibytes, h.ifm_data.ifi_obytes));
            }
        }
        off += len;
    }
}

/// BSD name of the interface carrying the default route.
pub fn primary_interface() -> Option<String> {
    extern "C" {
        fn SCDynamicStoreCopyValue(store: *const std::ffi::c_void, key: CFStringRef) -> *const std::ffi::c_void;
    }
    for key in ["State:/Network/Global/IPv4", "State:/Network/Global/IPv6"] {
        let key = CFString::new(key);
        // SAFETY: a null store is documented; the result follows the create rule.
        let v = unsafe {
            let p = SCDynamicStoreCopyValue(std::ptr::null(), key.as_concrete_TypeRef());
            (!p.is_null()).then(|| CFType::wrap_under_create_rule(p))
        };
        if let Some(name) = v.as_ref().and_then(iokit::as_dict).and_then(|d| iokit::dict_get(&d, "PrimaryInterface")).as_ref().and_then(iokit::string) {
            return Some(name);
        }
    }
    None
}

#[derive(Default)]
pub struct GpuReading {
    pub usage: f64,
    pub memory: u64,
    pub cores: Option<u32>,
    /// pid -> cumulative GPU nanoseconds
    pub per_pid: HashMap<i32, u64>,
}

pub fn gpu() -> GpuReading {
    let mut g = GpuReading::default();
    for acc in iokit::services("IOAccelerator").into_iter().flatten() {
        if let Some(d) = acc.prop("PerformanceStatistics").as_ref().and_then(iokit::as_dict) {
            g.usage = g.usage.max(iokit::dict_i64(&d, "Device Utilization %").unwrap_or(0) as f64);
            g.memory += iokit::dict_i64(&d, "In use system memory").unwrap_or(0).max(0) as u64;
        }
        g.cores = g.cores.or_else(|| acc.prop("gpu-core-count").as_ref().and_then(iokit::num_i64).map(|n| n as u32));
        for client in acc.children().into_iter().flatten() {
            client_time(&client, &mut g.per_pid);
        }
    }
    g
}

fn client_time(client: &IoObj, per_pid: &mut HashMap<i32, u64>) {
    let Some(usage) = client.prop("AppUsage") else { return };
    // SAFETY: type id checked before viewing the value as an array.
    let arr: CFArray = unsafe {
        if CFGetTypeID(usage.as_CFTypeRef()) != CFArrayGetTypeID() {
            return;
        }
        CFArray::wrap_under_get_rule(usage.as_CFTypeRef() as _)
    };
    if arr.is_empty() {
        return;
    }
    // "pid 598, WindowServer"
    let Some(pid) = client
        .prop("IOUserClientCreator")
        .as_ref()
        .and_then(iokit::string)
        .and_then(|s| s.strip_prefix("pid ")?.split(',').next()?.parse::<i32>().ok())
    else {
        return;
    };
    let mut total = 0u64;
    for item in arr.iter() {
        // SAFETY: elements of a CF array are CF objects; get rule retains.
        let v = unsafe { CFType::wrap_under_get_rule(*item) };
        if let Some(d) = iokit::as_dict(&v) {
            total += iokit::dict_i64(&d, "accumulatedGPUTime").unwrap_or(0).max(0) as u64;
        }
    }
    *per_pid.entry(pid).or_default() += total;
}

pub fn battery() -> Option<Battery> {
    let b = iokit::services("AppleSmartBattery")?.next()?;
    let int = |k: &str| b.prop(k).as_ref().and_then(iokit::num_i64);
    let flag = |k: &str| b.prop(k).as_ref().and_then(iokit::boolean);
    if !flag("BatteryInstalled").unwrap_or(true) {
        return None;
    }
    let (cur, max) = (int("CurrentCapacity")?, int("MaxCapacity")?.max(1));
    // Amperage is signed and negative while discharging; CFNumber keeps the two's complement.
    let watts = match (int("Amperage"), int("Voltage")) {
        (Some(ma), Some(mv)) => Some(-(ma as f64) * mv as f64 / 1_000_000.0 + 0.0),
        _ => None,
    };
    let health = match (int("NominalChargeCapacity"), int("DesignCapacity")) {
        (Some(n), Some(d)) if d > 0 => Some((n as f64 * 100.0 / d as f64).min(100.0).round()),
        _ => None,
    };
    Some(Battery {
        percent: (cur as f64 * 100.0 / max as f64).clamp(0.0, 100.0),
        charging: flag("IsCharging").unwrap_or(false),
        on_ac: flag("ExternalConnected").unwrap_or(false),
        watts,
        cycles: int("CycleCount").map(|v| v as u32),
        health_pct: health,
        minutes_left: int("TimeRemaining").filter(|&m| m > 0 && m < 65535).map(|m| m as u32),
        temperature: int("Temperature").map(|t| t as f64 / 100.0),
    })
}
