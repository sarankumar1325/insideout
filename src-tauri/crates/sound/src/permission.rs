//! "System Audio Recording" permission. A tap made without it delivers silence while the app stays
//! muted, so it is checked before any tap. macOS has no public API for this; if the private TCC
//! functions are missing the check reports `Unknowable` and the system's own prompt applies.

use block2::{Block, RcBlock};
use objc2::runtime::Bool;
use objc2_core_foundation::CFString;
use std::ffi::{c_void, CStr};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    Granted,
    Denied,
    NotAsked,
    Unknowable,
}

const SERVICE: &str = "kTCCServiceAudioCapture";

fn symbol(name: &CStr) -> Option<*mut c_void> {
    // SAFETY: constant, NUL-terminated strings; the handle is intentionally never closed.
    unsafe {
        let handle = libc::dlopen(
            c"/System/Library/PrivateFrameworks/TCC.framework/TCC".as_ptr(),
            libc::RTLD_NOW,
        );
        if handle.is_null() {
            return None;
        }
        let ptr = libc::dlsym(handle, name.as_ptr());
        (!ptr.is_null()).then_some(ptr)
    }
}

/// Never shows a prompt.
pub(crate) fn status() -> Permission {
    type Preflight = unsafe extern "C" fn(*const CFString, *const c_void) -> i32;
    let Some(ptr) = symbol(c"TCCAccessPreflight") else {
        return Permission::Unknowable;
    };
    let service = CFString::from_str(SERVICE);
    // SAFETY: signature of TCCAccessPreflight.
    let result = unsafe { std::mem::transmute::<*mut c_void, Preflight>(ptr)(&*service, std::ptr::null()) };
    match result {
        0 => Permission::Granted,
        1 => Permission::Denied,
        _ => Permission::NotAsked,
    }
}

/// Shows the system prompt without waiting for the answer.
pub(crate) fn request() {
    type Request = unsafe extern "C" fn(*const CFString, *const c_void, &Block<dyn Fn(Bool)>);
    let Some(ptr) = symbol(c"TCCAccessRequest") else {
        return;
    };
    let service = CFString::from_str(SERVICE);
    let done = RcBlock::new(|_granted: Bool| {});
    // SAFETY: signature of TCCAccessRequest; TCC copies the block.
    unsafe { std::mem::transmute::<*mut c_void, Request>(ptr)(&*service, std::ptr::null(), &done) };
}
