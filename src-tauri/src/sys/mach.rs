//! Mach host statistics, memory pressure and time base.
use std::sync::OnceLock;

#[repr(C)]
#[derive(Default)]
struct Timebase {
    numer: u32,
    denom: u32,
}

extern "C" {
    fn mach_timebase_info(info: *mut Timebase) -> i32;
    fn host_processor_info(host: u32, flavor: i32, count: *mut u32, info: *mut *mut i32, info_count: *mut u32) -> i32;
}

/// Converts mach absolute time units (what rusage reports) to nanoseconds.
pub fn mach_to_ns(t: u64) -> u64 {
    static TB: OnceLock<(u64, u64)> = OnceLock::new();
    let (n, d) = *TB.get_or_init(|| {
        let mut tb = Timebase::default();
        // SAFETY: fills the two-field struct.
        unsafe { mach_timebase_info(&mut tb) };
        if tb.denom == 0 { (1, 1) } else { (tb.numer as u64, tb.denom as u64) }
    });
    ((t as u128 * n as u128) / d as u128) as u64
}

/// Cumulative ticks for one core: user, system, idle, nice.
pub type Ticks = [u32; 4];

#[allow(deprecated)] // libc's mach items are fine here and avoid another crate
pub fn host() -> u32 {
    static HOST: OnceLock<u32> = OnceLock::new();
    // SAFETY: returns a send right we keep for the life of the process.
    *HOST.get_or_init(|| unsafe { libc::mach_host_self() })
}

#[allow(deprecated)]
pub fn core_ticks() -> Vec<Ticks> {
    const PROCESSOR_CPU_LOAD_INFO: i32 = 2;
    let (mut n, mut info, mut cnt) = (0u32, std::ptr::null_mut::<i32>(), 0u32);
    // SAFETY: the kernel allocates `info` in our address space; freed below.
    unsafe {
        if host_processor_info(host(), PROCESSOR_CPU_LOAD_INFO, &mut n, &mut info, &mut cnt) != 0 || info.is_null() {
            return Vec::new();
        }
        let out = (0..n as usize)
            .map(|i| {
                let p = info.add(i * 4) as *const u32;
                [*p, *p.add(1), *p.add(2), *p.add(3)]
            })
            .collect();
        libc::vm_deallocate(libc::mach_task_self(), info as usize, cnt as usize * 4);
        out
    }
}

#[derive(Default, Clone, Copy)]
pub struct VmCounts {
    pub internal: u64,
    pub purgeable: u64,
    pub external: u64,
    pub wired: u64,
    pub compressor: u64,
}

/// Page counts converted to bytes.
pub fn vm_counts() -> Option<VmCounts> {
    // SAFETY: vm_statistics64 is plain data; `count` states its size in 32-bit words.
    unsafe {
        let mut st: libc::vm_statistics64 = std::mem::zeroed();
        let mut count = (std::mem::size_of::<libc::vm_statistics64>() / 4) as u32;
        if libc::host_statistics64(host(), libc::HOST_VM_INFO64, &mut st as *mut _ as *mut i32, &mut count) != 0 {
            return None;
        }
        let page = libc::sysconf(libc::_SC_PAGESIZE) as u64;
        Some(VmCounts {
            internal: st.internal_page_count as u64 * page,
            purgeable: st.purgeable_count as u64 * page,
            external: st.external_page_count as u64 * page,
            wired: st.wire_count as u64 * page,
            compressor: st.compressor_page_count as u64 * page,
        })
    }
}

pub fn swap() -> (u64, u64) {
    // SAFETY: xsw_usage is plain data of the stated size.
    unsafe {
        let mut s: libc::xsw_usage = std::mem::zeroed();
        let mut len = std::mem::size_of::<libc::xsw_usage>();
        let mut mib = [libc::CTL_VM, libc::VM_SWAPUSAGE];
        if libc::sysctl(mib.as_mut_ptr(), 2, &mut s as *mut _ as *mut _, &mut len, std::ptr::null_mut(), 0) != 0 {
            return (0, 0);
        }
        (s.xsu_used, s.xsu_total)
    }
}

pub fn pressure() -> &'static str {
    match super::sysctl_value::<i32>("kern.memorystatus_vm_pressure_level") {
        Some(4) => "critical",
        Some(2) => "warning",
        _ => "normal",
    }
}
