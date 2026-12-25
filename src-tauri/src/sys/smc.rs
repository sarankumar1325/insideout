//! Read-only access to the System Management Controller (fans, system power).
use super::iokit::{IOServiceGetMatchingService, IOServiceMatching, IoObj};
use std::ffi::c_void;

extern "C" {
    fn IOServiceOpen(service: u32, owning_task: u32, kind: u32, connect: *mut u32) -> i32;
    fn IOServiceClose(connect: u32) -> i32;
    fn IOConnectCallStructMethod(connect: u32, selector: u32, input: *const c_void, input_size: usize, output: *mut c_void, output_size: *mut usize) -> i32;
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct KeyInfo {
    size: u32,
    kind: u32,
    attributes: u8,
}

/// The 80-byte parameter block AppleSMC expects.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Param {
    key: u32,
    vers: [u8; 6],
    plimit: [u32; 4],
    info: KeyInfo,
    result: u8,
    status: u8,
    data8: u8,
    data32: u32,
    bytes: [u8; 32],
}

pub struct Smc(u32);

impl Smc {
    pub fn open() -> Option<Smc> {
        // SAFETY: the matching dictionary is consumed; the service is released by IoObj.
        unsafe {
            let svc = IoObj(IOServiceGetMatchingService(0, IOServiceMatching(c"AppleSMC".as_ptr()) as _));
            if svc.0 == 0 {
                return None;
            }
            let mut conn = 0;
            #[allow(deprecated)]
            let task = libc::mach_task_self();
            (IOServiceOpen(svc.0, task, 0, &mut conn) == 0).then_some(Smc(conn))
        }
    }

    fn call(&self, input: &Param) -> Option<Param> {
        let mut out = Param::default();
        let mut size = std::mem::size_of::<Param>();
        // SAFETY: both blocks are `Param`-sized and the size is passed.
        let r = unsafe {
            IOConnectCallStructMethod(self.0, 2, input as *const _ as *const c_void, std::mem::size_of::<Param>(), &mut out as *mut _ as *mut c_void, &mut size)
        };
        (r == 0 && out.result == 0).then_some(out)
    }

    /// Name of the key at `index`, used to discover which sensors this Mac has.
    pub fn key_at(&self, index: u32) -> Option<String> {
        let out = self.call(&Param { data8: 8, data32: index, ..Default::default() })?;
        String::from_utf8(out.key.to_be_bytes().to_vec()).ok()
    }

    /// Reads a key and decodes the numeric types we care about.
    pub fn read(&self, key: &str) -> Option<f64> {
        let key = u32::from_be_bytes(key.as_bytes().try_into().ok()?);
        let info = self.call(&Param { key, data8: 9, ..Default::default() })?.info;
        let out = self.call(&Param { key, info, data8: 5, ..Default::default() })?;
        let b = &out.bytes;
        let v = match &info.kind.to_be_bytes() {
            b"flt " => f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
            b"ui8 " => b[0] as f64,
            b"ui16" => u16::from_be_bytes([b[0], b[1]]) as f64,
            b"ui32" => u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as f64,
            b"fpe2" => u16::from_be_bytes([b[0], b[1]]) as f64 / 4.0,
            b"sp78" => i16::from_be_bytes([b[0], b[1]]) as f64 / 256.0,
            _ => return None,
        };
        v.is_finite().then_some(v)
    }
}

impl Drop for Smc {
    fn drop(&mut self) {
        // SAFETY: we opened this connection.
        unsafe { IOServiceClose(self.0) };
    }
}
