//! Small, commented wrappers over the C APIs. All `unsafe` for sampling lives under here.
pub mod hid;
pub mod iokit;
pub mod mach;
pub mod proc;
pub mod smc;

use std::ffi::CString;

/// Reads a fixed-size sysctl value by name.
pub fn sysctl_value<T: Copy + Default>(name: &str) -> Option<T> {
    let c = CString::new(name).ok()?;
    let mut v = T::default();
    let mut len = std::mem::size_of::<T>();
    // SAFETY: `v` is a plain value of `len` bytes; the kernel writes at most `len`.
    let r = unsafe { libc::sysctlbyname(c.as_ptr(), &mut v as *mut T as *mut _, &mut len, std::ptr::null_mut(), 0) };
    (r == 0).then_some(v)
}

pub fn sysctl_string(name: &str) -> Option<String> {
    let c = CString::new(name).ok()?;
    let mut buf = [0u8; 256];
    let mut len = buf.len();
    // SAFETY: the buffer length is passed in `len`.
    let r = unsafe { libc::sysctlbyname(c.as_ptr(), buf.as_mut_ptr() as *mut _, &mut len, std::ptr::null_mut(), 0) };
    (r == 0).then(|| String::from_utf8_lossy(&buf[..len]).trim_end_matches('\0').to_string())
}

/// Two-call sysctl for variable-size results, reusing `buf` between calls.
pub fn sysctl_mib(mib: &mut [i32], buf: &mut Vec<u8>) -> bool {
    for _ in 0..3 {
        let mut len = 0usize;
        // SAFETY: a null buffer asks for the required size.
        if unsafe { libc::sysctl(mib.as_mut_ptr(), mib.len() as _, std::ptr::null_mut(), &mut len, std::ptr::null_mut(), 0) } != 0 {
            return false;
        }
        buf.resize(len + len / 8 + 1024, 0);
        let mut len = buf.len();
        // SAFETY: `len` is the real capacity of `buf`.
        if unsafe { libc::sysctl(mib.as_mut_ptr(), mib.len() as _, buf.as_mut_ptr() as *mut _, &mut len, std::ptr::null_mut(), 0) } == 0 {
            buf.truncate(len);
            return true;
        }
    }
    false
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub fn home_dir() -> std::path::PathBuf {
    std::env::var_os("HOME").map(Into::into).unwrap_or_else(|| "/".into())
}
