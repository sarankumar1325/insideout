//! IOKit registry access. Objects are released by `IoObj`, properties by core-foundation.
use core_foundation::base::{CFType, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::data::CFData;
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef, CFMutableDictionaryRef};
use core_foundation::number::CFNumber;
use core_foundation::string::{CFString, CFStringRef};
use std::ffi::{c_char, CString};

pub type IoObjectT = u32;
pub type KernReturn = i32;
const RECURSE_PARENTS: u32 = 0x1 | 0x2; // kIORegistryIterateRecursively | kIORegistryIterateParents

extern "C" {
    pub fn IOServiceMatching(name: *const c_char) -> CFMutableDictionaryRef;
    pub fn IOServiceGetMatchingServices(port: u32, matching: CFDictionaryRef, iter: *mut IoObjectT) -> KernReturn;
    pub fn IOServiceGetMatchingService(port: u32, matching: CFDictionaryRef) -> IoObjectT;
    pub fn IOIteratorNext(iter: IoObjectT) -> IoObjectT;
    pub fn IOObjectRelease(obj: IoObjectT) -> KernReturn;
    fn IORegistryEntryCreateCFProperty(entry: IoObjectT, key: CFStringRef, alloc: *const std::ffi::c_void, options: u32) -> *const std::ffi::c_void;
    fn IORegistryEntrySearchCFProperty(entry: IoObjectT, plane: *const c_char, key: CFStringRef, alloc: *const std::ffi::c_void, options: u32) -> *const std::ffi::c_void;
    fn IORegistryEntryGetChildIterator(entry: IoObjectT, plane: *const c_char, iter: *mut IoObjectT) -> KernReturn;
}

const SERVICE_PLANE: &[u8] = b"IOService\0";

/// Owned IOKit object reference.
pub struct IoObj(pub IoObjectT);
impl Drop for IoObj {
    fn drop(&mut self) {
        if self.0 != 0 {
            // SAFETY: we own exactly one reference.
            unsafe { IOObjectRelease(self.0) };
        }
    }
}

pub struct IoIter(IoObj);
impl Iterator for IoIter {
    type Item = IoObj;
    fn next(&mut self) -> Option<IoObj> {
        // SAFETY: iterator is valid for the life of `self`.
        let o = unsafe { IOIteratorNext(self.0 .0) };
        (o != 0).then_some(IoObj(o))
    }
}

/// All services of an IOKit class (including subclasses).
pub fn services(class: &str) -> Option<IoIter> {
    let c = CString::new(class).ok()?;
    let mut it = 0;
    // SAFETY: IOServiceGetMatchingServices consumes the matching dictionary.
    let r = unsafe { IOServiceGetMatchingServices(0, IOServiceMatching(c.as_ptr()) as _, &mut it) };
    (r == 0 && it != 0).then(|| IoIter(IoObj(it)))
}

/// Services matching an arbitrary dictionary (consumed by IOKit).
pub fn services_matching(dict: CFDictionary<CFString, CFType>) -> Option<IoIter> {
    let raw = dict.as_concrete_TypeRef();
    std::mem::forget(dict); // ownership moves to IOKit
    let mut it = 0;
    // SAFETY: `raw` carries the reference we just forgot.
    let r = unsafe { IOServiceGetMatchingServices(0, raw, &mut it) };
    (r == 0 && it != 0).then(|| IoIter(IoObj(it)))
}

fn wrap(p: *const std::ffi::c_void) -> Option<CFType> {
    // SAFETY: Create-rule reference, released when the CFType drops.
    (!p.is_null()).then(|| unsafe { CFType::wrap_under_create_rule(p) })
}

impl IoObj {
    pub fn prop(&self, key: &str) -> Option<CFType> {
        let k = CFString::new(key);
        // SAFETY: valid entry and key.
        wrap(unsafe { IORegistryEntryCreateCFProperty(self.0, k.as_concrete_TypeRef(), std::ptr::null(), 0) })
    }

    /// Looks the key up on this entry and its parents.
    pub fn search_up(&self, key: &str) -> Option<CFType> {
        let k = CFString::new(key);
        // SAFETY: valid entry, plane name and key.
        wrap(unsafe { IORegistryEntrySearchCFProperty(self.0, SERVICE_PLANE.as_ptr() as _, k.as_concrete_TypeRef(), std::ptr::null(), RECURSE_PARENTS) })
    }

    pub fn children(&self) -> Option<IoIter> {
        let mut it = 0;
        // SAFETY: valid entry and plane.
        let r = unsafe { IORegistryEntryGetChildIterator(self.0, SERVICE_PLANE.as_ptr() as _, &mut it) };
        (r == 0 && it != 0).then(|| IoIter(IoObj(it)))
    }
}

pub type Dict = CFDictionary<CFString, CFType>;

pub fn as_dict(v: &CFType) -> Option<Dict> {
    use core_foundation::dictionary::CFDictionaryGetTypeID;
    // SAFETY: type id checked before the cast; get-rule retains.
    unsafe {
        (core_foundation::base::CFGetTypeID(v.as_CFTypeRef()) == CFDictionaryGetTypeID())
            .then(|| Dict::wrap_under_get_rule(v.as_CFTypeRef() as CFDictionaryRef))
    }
}

pub fn dict_get(d: &Dict, key: &str) -> Option<CFType> {
    d.find(CFString::new(key)).map(|v| (*v).clone())
}

pub fn num_i64(v: &CFType) -> Option<i64> {
    v.downcast::<CFNumber>().and_then(|n| n.to_i64())
}
pub fn dict_i64(d: &Dict, key: &str) -> Option<i64> {
    dict_get(d, key).as_ref().and_then(num_i64)
}
pub fn string(v: &CFType) -> Option<String> {
    v.downcast::<CFString>().map(|s| s.to_string())
}
pub fn boolean(v: &CFType) -> Option<bool> {
    v.downcast::<CFBoolean>().map(|b| b.into())
}
#[allow(dead_code)]
pub fn data(v: &CFType) -> Option<CFData> {
    v.downcast::<CFData>()
}
