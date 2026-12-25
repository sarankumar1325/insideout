//! Temperature sensors through IOHIDEventSystemClient (private IOKit API).
use core_foundation::array::{CFArray, CFArrayRef};
use core_foundation::base::{CFType, CFTypeRef, TCFType};
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::number::CFNumber;
use core_foundation::string::{CFString, CFStringRef};
use std::ffi::c_void;

type Ref = *const c_void;

extern "C" {
    fn IOHIDEventSystemClientCreate(allocator: Ref) -> Ref;
    fn IOHIDEventSystemClientSetMatching(client: Ref, matching: CFDictionaryRef) -> i32;
    fn IOHIDEventSystemClientCopyServices(client: Ref) -> CFArrayRef;
    fn IOHIDServiceClientCopyProperty(service: Ref, key: CFStringRef) -> CFTypeRef;
    fn IOHIDServiceClientCopyEvent(service: Ref, kind: i64, options: i32, timestamp: i64) -> Ref;
    fn IOHIDEventGetFloatValue(event: Ref, field: i32) -> f64;
}

const EVENT_TEMPERATURE: i64 = 15;

/// Holds the client and the sensor services so each read only copies events.
pub struct TempReader {
    _client: CFType,
    services: CFArray,
    pub names: Vec<String>,
}

// SAFETY: the CF objects are only used through `&mut self`/`&self` behind the owner's mutex.
unsafe impl Send for TempReader {}

impl TempReader {
    pub fn new() -> Option<TempReader> {
        // SAFETY: create/copy results are wrapped so CF releases them.
        unsafe {
            let raw = IOHIDEventSystemClientCreate(std::ptr::null());
            if raw.is_null() {
                return None;
            }
            let client = CFType::wrap_under_create_rule(raw);
            let matching = CFDictionary::from_CFType_pairs(&[
                (CFString::new("PrimaryUsagePage"), CFNumber::from(0xff00i32)),
                (CFString::new("PrimaryUsage"), CFNumber::from(5i32)),
            ]);
            IOHIDEventSystemClientSetMatching(raw, matching.as_concrete_TypeRef());
            let arr = IOHIDEventSystemClientCopyServices(raw);
            if arr.is_null() {
                return None;
            }
            let services: CFArray = CFArray::wrap_under_create_rule(arr);
            let key = CFString::new("Product");
            let names = services
                .iter()
                .map(|s| {
                    let p = IOHIDServiceClientCopyProperty(*s, key.as_concrete_TypeRef());
                    if p.is_null() {
                        String::new()
                    } else {
                        CFType::wrap_under_create_rule(p).downcast::<CFString>().map(|s| s.to_string()).unwrap_or_default()
                    }
                })
                .collect();
            Some(TempReader { _client: client, services, names })
        }
    }

    /// Temperature of each service for which `want` is true, as (index, celsius).
    pub fn read(&self, want: impl Fn(usize) -> bool) -> Vec<(usize, f64)> {
        let mut out = Vec::new();
        for (i, s) in self.services.iter().enumerate() {
            if !want(i) {
                continue;
            }
            // SAFETY: service is owned by the array; the event is released by CFType.
            unsafe {
                let e = IOHIDServiceClientCopyEvent(*s, EVENT_TEMPERATURE, 0, 0);
                if e.is_null() {
                    continue;
                }
                let v = IOHIDEventGetFloatValue(e, (EVENT_TEMPERATURE as i32) << 16);
                drop(CFType::wrap_under_create_rule(e));
                if v > 0.0 && v < 150.0 {
                    out.push((i, v));
                }
            }
        }
        out
    }
}
