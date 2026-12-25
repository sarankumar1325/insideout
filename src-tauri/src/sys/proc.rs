//! libproc and sysctl process queries. Struct offsets were checked against the SDK headers.
use std::ffi::{c_void, CStr};

pub const SSTOP: u8 = 4;

#[derive(Clone, Copy)]
pub struct KProc {
    pub pid: i32,
    pub ppid: i32,
    pub uid: u32,
    pub stat: u8,
    pub start_ms: u64,
    pub comm: [u8; 17],
}

impl KProc {
    pub fn comm_str(&self) -> String {
        let end = self.comm.iter().position(|&c| c == 0).unwrap_or(self.comm.len());
        String::from_utf8_lossy(&self.comm[..end]).into_owned()
    }
}

// struct kinfo_proc layout (arm64 and x86_64 agree).
const KINFO_SIZE: usize = 648;
const K_START: usize = 0;
const K_STAT: usize = 36;
const K_PID: usize = 40;
const K_COMM: usize = 243;
const K_UID: usize = 420;
const K_PPID: usize = 560;

fn rd<const N: usize>(b: &[u8], off: usize) -> [u8; N] {
    let mut a = [0u8; N];
    a.copy_from_slice(&b[off..off + N]);
    a
}

/// Every process with one sysctl, including those owned by other users.
pub fn list(buf: &mut Vec<u8>, out: &mut Vec<KProc>) {
    out.clear();
    let mut mib = [libc::CTL_KERN, libc::KERN_PROC, libc::KERN_PROC_ALL];
    if !super::sysctl_mib(&mut mib, buf) {
        return;
    }
    for r in buf.chunks_exact(KINFO_SIZE) {
        let sec = i64::from_ne_bytes(rd(r, K_START));
        let usec = i32::from_ne_bytes(rd(r, K_START + 8));
        let mut comm = [0u8; 17];
        comm.copy_from_slice(&r[K_COMM..K_COMM + 17]);
        out.push(KProc {
            pid: i32::from_ne_bytes(rd(r, K_PID)),
            ppid: i32::from_ne_bytes(rd(r, K_PPID)),
            uid: u32::from_ne_bytes(rd(r, K_UID)),
            stat: r[K_STAT],
            start_ms: (sec.max(0) as u64) * 1000 + (usec.max(0) as u64) / 1000,
            comm,
        });
    }
}

/// Start time of one pid, to guard against pid reuse.
pub fn start_ms(pid: i32) -> Option<u64> {
    let mut mib = [libc::CTL_KERN, libc::KERN_PROC, libc::KERN_PROC_PID, pid];
    let mut buf = Vec::new();
    if !super::sysctl_mib(&mut mib, &mut buf) || buf.len() < KINFO_SIZE {
        return None;
    }
    let sec = i64::from_ne_bytes(rd(&buf, K_START));
    let usec = i32::from_ne_bytes(rd(&buf, K_START + 8));
    Some((sec.max(0) as u64) * 1000 + (usec.max(0) as u64) / 1000)
}

#[derive(Clone, Copy, Default)]
pub struct Usage {
    pub cpu_ns: u64,
    pub footprint: u64,
    pub disk_read: u64,
    pub disk_write: u64,
    pub energy_nj: u64,
}

/// `None` means the process belongs to someone else (or has exited).
pub fn rusage(pid: i32) -> Option<Usage> {
    // rusage_info_v6 is 464 bytes: a 16-byte uuid followed by u64 fields.
    let mut b = [0u64; 58];
    // SAFETY: the buffer is exactly the size of the V6 structure.
    let r = unsafe { libc::proc_pid_rusage(pid, 6, b.as_mut_ptr() as *mut libc::rusage_info_t) };
    if r != 0 {
        return None;
    }
    let at = |byte: usize| b[byte / 8];
    Some(Usage {
        cpu_ns: super::mach::mach_to_ns(at(16) + at(24)), // ri_user_time + ri_system_time
        footprint: at(72),
        disk_read: at(144),
        disk_write: at(152),
        energy_nj: at(336),
    })
}

pub fn thread_count(pid: i32) -> u32 {
    // SAFETY: proc_taskinfo is plain data of the stated size.
    unsafe {
        let mut t: libc::proc_taskinfo = std::mem::zeroed();
        let sz = std::mem::size_of_val(&t) as i32;
        if libc::proc_pidinfo(pid, libc::PROC_PIDTASKINFO, 0, &mut t as *mut _ as *mut c_void, sz) == sz {
            t.pti_threadnum.max(0) as u32
        } else {
            0
        }
    }
}

pub fn path(pid: i32) -> Option<String> {
    let mut buf = [0u8; 4096];
    // SAFETY: buffer size passed alongside.
    let n = unsafe { libc::proc_pidpath(pid, buf.as_mut_ptr() as *mut c_void, buf.len() as u32) };
    (n > 0).then(|| String::from_utf8_lossy(&buf[..n as usize]).into_owned())
}

/// The longer (32 char) BSD name, readable for our own processes only.
pub fn name(pid: i32) -> Option<String> {
    let mut buf = [0u8; 128];
    // SAFETY: buffer size passed alongside.
    let n = unsafe { libc::proc_name(pid, buf.as_mut_ptr() as *mut c_void, buf.len() as u32) };
    (n > 0).then(|| String::from_utf8_lossy(&buf[..n as usize]).into_owned())
}

/// The process that macOS holds responsible for `pid` (private libSystem call).
pub fn responsible(pid: i32) -> i32 {
    extern "C" {
        fn responsibility_get_pid_responsible_for_pid(pid: i32) -> i32;
    }
    // SAFETY: takes and returns a pid; negative means unknown.
    let r = unsafe { responsibility_get_pid_responsible_for_pid(pid) };
    if r > 0 { r } else { pid }
}

pub fn user_name(uid: u32) -> String {
    let mut buf = [0i8; 1024];
    // SAFETY: getpwuid_r writes into the buffers we supply.
    unsafe {
        let mut pw: libc::passwd = std::mem::zeroed();
        let mut res = std::ptr::null_mut();
        if libc::getpwuid_r(uid, &mut pw, buf.as_mut_ptr(), buf.len(), &mut res) == 0 && !res.is_null() {
            return CStr::from_ptr(pw.pw_name).to_string_lossy().into_owned();
        }
    }
    uid.to_string()
}

/// argv of a process we own.
pub fn args(pid: i32) -> Vec<String> {
    let mut mib = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
    let mut buf = vec![0u8; 64 * 1024];
    let mut len = buf.len();
    // SAFETY: `len` is the capacity of `buf`.
    if unsafe { libc::sysctl(mib.as_mut_ptr(), 3, buf.as_mut_ptr() as *mut _, &mut len, std::ptr::null_mut(), 0) } != 0 || len < 4 {
        return Vec::new();
    }
    let argc = i32::from_ne_bytes(rd(&buf, 0)).max(0) as usize;
    let mut rest = &buf[4..len];
    // skip the exec path and the NUL padding after it
    let end = rest.iter().position(|&c| c == 0).unwrap_or(rest.len());
    rest = &rest[end..];
    let skip = rest.iter().position(|&c| c != 0).unwrap_or(rest.len());
    rest = &rest[skip..];
    rest.split(|&c| c == 0).take(argc.min(64)).map(|s| String::from_utf8_lossy(s).into_owned()).collect()
}

/// Current working directory.
pub fn cwd(pid: i32) -> Option<String> {
    const SIZE: usize = 2352; // sizeof(struct proc_vnodepathinfo)
    const CDIR_PATH: usize = 152; // offsetof(.., pvi_cdir.vip_path)
    const PROC_PIDVNODEPATHINFO: i32 = 9;
    let mut buf = vec![0u8; SIZE];
    // SAFETY: buffer is exactly the structure size.
    let n = unsafe { libc::proc_pidinfo(pid, PROC_PIDVNODEPATHINFO, 0, buf.as_mut_ptr() as *mut c_void, SIZE as i32) };
    if n != SIZE as i32 {
        return None;
    }
    let p = &buf[CDIR_PATH..CDIR_PATH + 1024];
    let end = p.iter().position(|&c| c == 0)?;
    (end > 0).then(|| String::from_utf8_lossy(&p[..end]).into_owned())
}

/// TCP ports this process is listening on.
pub fn listening_ports(pid: i32) -> Vec<u16> {
    const PROC_PIDLISTFDS: i32 = 1;
    const PROC_PIDFDSOCKETINFO: i32 = 3;
    const FDTYPE_SOCKET: u32 = 2;
    const FDINFO: usize = 8;
    const SOCKET_FDINFO: usize = 792;
    const SOI_FAMILY: usize = 184;
    const SOI_KIND: usize = 256;
    const LPORT: usize = 268;
    const TCP_STATE: usize = 344;
    const SOCKINFO_TCP: i32 = 2;
    const TSI_S_LISTEN: i32 = 1;

    // SAFETY: a null buffer asks for the size needed.
    let need = unsafe { libc::proc_pidinfo(pid, PROC_PIDLISTFDS, 0, std::ptr::null_mut(), 0) };
    if need <= 0 {
        return Vec::new();
    }
    let mut fds = vec![0u8; need as usize + 16 * FDINFO];
    // SAFETY: capacity passed alongside.
    let got = unsafe { libc::proc_pidinfo(pid, PROC_PIDLISTFDS, 0, fds.as_mut_ptr() as *mut c_void, fds.len() as i32) };
    let mut ports = Vec::new();
    let mut info = [0u8; SOCKET_FDINFO];
    for fd in fds[..got.max(0) as usize].chunks_exact(FDINFO) {
        if u32::from_ne_bytes(rd(fd, 4)) != FDTYPE_SOCKET {
            continue;
        }
        let n = i32::from_ne_bytes(rd(fd, 0));
        // SAFETY: buffer is exactly sizeof(struct socket_fdinfo).
        let r = unsafe { libc::proc_pidfdinfo(pid, n, PROC_PIDFDSOCKETINFO, info.as_mut_ptr() as *mut c_void, SOCKET_FDINFO as i32) };
        if r != SOCKET_FDINFO as i32 {
            continue;
        }
        let family = i32::from_ne_bytes(rd(&info, SOI_FAMILY));
        if (family != libc::AF_INET && family != libc::AF_INET6)
            || i32::from_ne_bytes(rd(&info, SOI_KIND)) != SOCKINFO_TCP
            || i32::from_ne_bytes(rd(&info, TCP_STATE)) != TSI_S_LISTEN
        {
            continue;
        }
        // insi_lport holds the port in network byte order in its low 16 bits
        let port = u16::from_be_bytes([info[LPORT], info[LPORT + 1]]);
        if port != 0 && !ports.contains(&port) {
            ports.push(port);
        }
    }
    ports.sort_unstable();
    ports
}
