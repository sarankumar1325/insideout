//! One `Sampler::tick` turns kernel counters into a `Snapshot` plus a process table.
pub mod devices;
pub mod nettop;
pub mod ownership;
pub mod temps;

use crate::sys::{self, mach, proc};
use crate::types::*;
use ownership::{AppMeta, Identity, Resolver};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Instant;

type Key = (i32, u64); // pid, start time

#[derive(Clone)]
pub struct ProcRow {
    pub pid: i32,
    pub uid: u32,
    pub start_ms: u64,
    pub ident: Arc<Identity>,
    pub limited: bool,
    pub paused: bool,
    pub cpu: f64,
    /// share of one core, smoothed over a few minutes
    pub cpu_avg_core: f64,
    pub memory: u64,
    pub disk_read: f64,
    pub disk_write: f64,
    pub net_down: f64,
    pub net_up: f64,
    pub gpu: f64,
    pub watts: f64,
    pub threads: u32,
    pub cpu_ns: u64,
}

pub struct Sample {
    pub snapshot: Snapshot,
    pub procs: Vec<ProcRow>,
}

struct Prev {
    usage: proc::Usage,
    cpu_avg_core: f64,
}

/// Bytes moved between two readings of an interface counter. macOS truncates these
/// counters to 32 bits for ordinary apps, so they wrap every 4 GiB; a jump that only
/// makes sense as more than 2 GiB in one tick means the interface was reset.
pub fn counter_delta(old: u64, new: u64) -> u64 {
    if new >= old {
        return new - old;
    }
    match (u32::try_from(old), u32::try_from(new)) {
        (Ok(o), Ok(n)) => Some(n.wrapping_sub(o)).filter(|&d| d < 1 << 31).map_or(0, u64::from),
        _ => 0,
    }
}

#[derive(Default, Clone, Copy)]
pub struct Today {
    pub day: u32,
    pub down: u64,
    pub up: u64,
}

/// Local calendar day as yyyymmdd.
pub fn local_day(ms: u64) -> u32 {
    let t = (ms / 1000) as libc::time_t;
    // SAFETY: localtime_r writes into our struct.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        tm
    };
    ((tm.tm_year + 1900) * 10000 + (tm.tm_mon + 1) * 100 + tm.tm_mday) as u32
}

pub struct Sampler {
    resolver: Resolver,
    idents: HashMap<Key, Arc<Identity>>,
    prev: HashMap<Key, Prev>,
    /// GPU time is visible for every process, including ones we cannot otherwise read
    prev_gpu: HashMap<i32, u64>,
    prev_ticks: Vec<mach::Ticks>,
    prev_disk: (u64, u64),
    prev_net: HashMap<u16, (u64, u64)>,
    net_now: HashMap<u16, (u64, u64)>,
    prev_at: Option<(Instant, u64)>,
    proc_buf: Vec<u8>,
    net_buf: Vec<u8>,
    kprocs: Vec<proc::KProc>,
    space: (u64, u64),
    space_at: Option<Instant>,
    iface: Option<String>,
    iface_at: Option<Instant>,
    boot_ms: u64,
    mem_total: u64,
    pub today: Today,
    pub thermals: Arc<Mutex<temps::Thermals>>,
    pub nettop: Option<nettop::NetTop>,
}

fn boot_ms() -> u64 {
    // SAFETY: KERN_BOOTTIME yields a timeval of the stated size.
    unsafe {
        let mut tv: libc::timeval = std::mem::zeroed();
        let mut len = std::mem::size_of_val(&tv);
        let mut mib = [libc::CTL_KERN, libc::KERN_BOOTTIME];
        libc::sysctl(mib.as_mut_ptr(), 2, &mut tv as *mut _ as *mut _, &mut len, std::ptr::null_mut(), 0);
        tv.tv_sec as u64 * 1000
    }
}

fn pct(part: f64, whole: f64) -> f64 {
    if whole > 0.0 { (part / whole * 100.0).clamp(0.0, 100.0) } else { 0.0 }
}

impl Sampler {
    pub fn new(thermals: Arc<Mutex<temps::Thermals>>, nettop: Option<nettop::NetTop>) -> Sampler {
        Sampler {
            resolver: Resolver::default(),
            idents: HashMap::new(),
            prev: HashMap::new(),
            prev_gpu: HashMap::new(),
            prev_ticks: Vec::new(),
            prev_disk: (0, 0),
            prev_net: HashMap::new(),
            net_now: HashMap::new(),
            prev_at: None,
            proc_buf: Vec::new(),
            net_buf: Vec::new(),
            kprocs: Vec::new(),
            space: (0, 0),
            space_at: None,
            iface: None,
            iface_at: None,
            boot_ms: boot_ms(),
            mem_total: sys::sysctl_value("hw.memsize").unwrap_or(0),
            today: Today::default(),
            thermals,
            nettop,
        }
    }

    /// Current pid, start time and owning app of every process. Used before signalling.
    pub fn members() -> Vec<(proc::KProc, Arc<AppMeta>)> {
        let mut resolver = Resolver::default();
        let (mut buf, mut list) = (Vec::new(), Vec::new());
        proc::list(&mut buf, &mut list);
        list.iter().map(|p| (*p, ownership::identify(&mut resolver, p).meta)).collect()
    }

    /// `paused_by_us` holds app ids we have stopped. Rates are zero on the first call.
    pub fn tick(&mut self, paused_by_us: &HashSet<String>) -> Sample {
        let ts = sys::now_ms();
        let now = Instant::now();
        let dt = self.prev_at.map_or(0.0, |(at, _)| now.duration_since(at).as_secs_f64());
        let last_ts = self.prev_at.map_or(u64::MAX, |(_, t)| t);
        self.prev_at = Some((now, ts));
        let per_sec = |v: u64| if dt > 0.0 { v as f64 / dt } else { 0.0 };

        // whole-machine CPU. Logical CPU order on Apple silicon is efficiency cores first.
        let ticks = mach::core_ticks();
        let ncpu = ticks.len().max(1) as f64;
        let mut cores = Vec::with_capacity(ticks.len());
        let (mut user, mut system, mut all) = (0u64, 0u64, 0u64);
        for (i, t) in ticks.iter().enumerate() {
            let p = self.prev_ticks.get(i).copied().unwrap_or(*t);
            let d: [u64; 4] = std::array::from_fn(|k| t[k].wrapping_sub(p[k]) as u64);
            let total: u64 = d.iter().sum();
            cores.push(pct((d[0] + d[1] + d[3]) as f64, total as f64));
            user += d[0] + d[3];
            system += d[1];
            all += total;
        }
        self.prev_ticks = ticks;
        let (user, system) = (pct(user as f64, all as f64), pct(system as f64, all as f64));

        let gpu = devices::gpu();
        let net_rates = self.nettop.as_ref().map(|n| n.rates()).unwrap_or_default();

        // processes
        proc::list(&mut self.proc_buf, &mut self.kprocs);
        let mut procs = Vec::with_capacity(self.kprocs.len());
        let mut alive = HashSet::with_capacity(self.kprocs.len());
        let smooth = if dt > 0.0 { (dt / 180.0).min(1.0) } else { 1.0 };
        for k in &self.kprocs {
            let key = (k.pid, k.start_ms);
            alive.insert(key);
            let resolver = &mut self.resolver;
            let ident = self.idents.entry(key).or_insert_with(|| Arc::new(ownership::identify(resolver, k))).clone();
            let (net_down, net_up) = net_rates.get(&k.pid).copied().unwrap_or_default();
            let mut row = ProcRow {
                pid: k.pid,
                uid: k.uid,
                start_ms: k.start_ms,
                ident,
                limited: true,
                paused: k.stat == proc::SSTOP,
                cpu: 0.0,
                cpu_avg_core: 0.0,
                memory: 0,
                disk_read: 0.0,
                disk_write: 0.0,
                net_down,
                net_up,
                gpu: 0.0,
                watts: 0.0,
                threads: 0,
                cpu_ns: 0,
            };
            if let Some(u) = (k.pid > 0).then(|| proc::rusage(k.pid)).flatten() {
                row.limited = false;
                row.memory = u.footprint;
                row.cpu_ns = u.cpu_ns;
                row.threads = proc::thread_count(k.pid);
                // a process born since the last tick has all of its counters in this interval
                let born = k.start_ms >= last_ts;
                let old = self.prev.get(&key);
                let base = old.map(|p| p.usage).or_else(|| born.then(proc::Usage::default));
                let mut core_share = 0.0;
                if let (Some(b), true) = (base, dt > 0.0) {
                    core_share = u.cpu_ns.saturating_sub(b.cpu_ns) as f64 / 1e9 / dt * 100.0;
                    row.cpu = (core_share / ncpu).min(100.0);
                    row.disk_read = per_sec(u.disk_read.saturating_sub(b.disk_read));
                    row.disk_write = per_sec(u.disk_write.saturating_sub(b.disk_write));
                    row.watts = u.energy_nj.saturating_sub(b.energy_nj) as f64 / 1e9 / dt;
                }
                row.cpu_avg_core = match old {
                    Some(p) => p.cpu_avg_core + (core_share - p.cpu_avg_core) * smooth,
                    None => core_share,
                };
                self.prev.insert(key, Prev { usage: u, cpu_avg_core: row.cpu_avg_core });
            }
            if let (Some(&now_ns), Some(&before), true) = (gpu.per_pid.get(&k.pid), self.prev_gpu.get(&k.pid), dt > 0.0) {
                row.gpu = (now_ns.saturating_sub(before) as f64 / 1e9 / dt * 100.0).min(100.0);
            }
            procs.push(row);
        }
        self.prev_gpu.clone_from(&gpu.per_pid);
        self.idents.retain(|k, _| alive.contains(k));
        self.prev.retain(|k, _| alive.contains(k));

        // memory, as Activity Monitor counts it
        let vm = mach::vm_counts().unwrap_or_default();
        let total = self.mem_total;
        let app = vm.internal.saturating_sub(vm.purgeable);
        let used = app + vm.wired + vm.compressor;
        let cached = vm.external + vm.purgeable;
        let (swap_used, swap_total) = mach::swap();
        let memory = Memory {
            total,
            used,
            app,
            wired: vm.wired,
            compressed: vm.compressor,
            cached,
            free: total.saturating_sub(used + cached),
            swap_used,
            swap_total,
            pressure: mach::pressure(),
        };

        // disk
        let disk_now = devices::disk_bytes();
        let (read_bps, write_bps) = (per_sec(disk_now.0.saturating_sub(self.prev_disk.0)), per_sec(disk_now.1.saturating_sub(self.prev_disk.1)));
        self.prev_disk = disk_now;
        if self.space_at.is_none_or(|a| a.elapsed().as_secs() >= 60) {
            self.space = devices::volume_space();
            self.space_at = Some(now);
        }

        // network
        devices::net_bytes(&mut self.net_buf, &mut self.net_now);
        let (mut down, mut up) = (0u64, 0u64);
        for (i, (r, s)) in &self.net_now {
            if let Some((pr, ps)) = self.prev_net.get(i) {
                down += counter_delta(*pr, *r);
                up += counter_delta(*ps, *s);
            }
        }
        std::mem::swap(&mut self.prev_net, &mut self.net_now);
        let day = local_day(ts);
        if self.today.day != day {
            self.today = Today { day, down: 0, up: 0 };
        }
        self.today.down += down;
        self.today.up += up;
        if self.iface_at.is_none_or(|a| a.elapsed().as_secs() >= 10) {
            self.iface = devices::primary_interface();
            self.iface_at = Some(now);
        }

        let (thermal_cpu, thermal_gpu, system_watts) = {
            let t = self.thermals.lock().unwrap();
            let (c, g) = t.summary();
            (c, g, t.system_watts())
        };

        let usage = (user + system).min(100.0);
        let thread_count = procs.iter().map(|p| p.threads).sum();
        let apps = group(&procs, usage, paused_by_us);
        let mut load = [0.0f64; 3];
        // SAFETY: array of the length we pass.
        unsafe { libc::getloadavg(load.as_mut_ptr(), 3) };

        let snapshot = Snapshot {
            ts,
            uptime_sec: ts.saturating_sub(self.boot_ms) / 1000,
            cpu: Cpu { usage, user, system, load, cores, process_count: procs.len() as u32, thread_count },
            memory,
            disk: Disk { read_bps, write_bps, total: self.space.0, free: self.space.1 },
            network: Network {
                down_bps: per_sec(down),
                up_bps: per_sec(up),
                today_down: self.today.down,
                today_up: self.today.up,
                iface: self.iface.clone(),
            },
            gpu: Gpu { usage: gpu.usage, memory: gpu.memory },
            energy: Energy { system_watts, battery: devices::battery() },
            thermal: Thermal { cpu: thermal_cpu, gpu: thermal_gpu, state: thermal_state() },
            apps,
        };
        Sample { snapshot, procs }
    }
}

fn group(procs: &[ProcRow], usage: f64, paused_by_us: &HashSet<String>) -> Vec<AppGroup> {
    let own_pid = std::process::id() as i32;
    let mut index: HashMap<&str, usize> = HashMap::new();
    let mut apps: Vec<AppGroup> = Vec::new();
    for p in procs {
        let m = &p.ident.meta;
        let i = *index.entry(m.id.as_str()).or_insert_with(|| {
            apps.push(AppGroup {
                id: m.id.clone(),
                name: m.name.clone(),
                path: m.path.clone(),
                kind: m.kind,
                can_quit: !m.protected,
                paused: paused_by_us.contains(&m.id),
                ..Default::default()
            });
            apps.len() - 1
        });
        let a = &mut apps[i];
        a.process_count += 1;
        a.limited |= p.limited;
        a.cpu += p.cpu;
        a.memory += p.memory;
        a.disk_read += p.disk_read;
        a.disk_write += p.disk_write;
        a.net_down += p.net_down;
        a.net_up += p.net_up;
        a.gpu += p.gpu;
        a.watts += p.watts;
        a.threads += p.threads;
        a.cpu_time_sec += p.cpu_ns as f64 / 1e9;
        a.paused |= p.paused;
        if p.pid == own_pid || p.pid <= 1 {
            a.can_quit = false;
        }
    }
    // Processes of other users cannot be read. The difference between the machine's busy
    // time and what we could attribute is theirs (and the kernel's), so it goes to macOS.
    let attributed: f64 = apps.iter().map(|a| a.cpu).sum();
    if let Some(sys) = apps.iter_mut().find(|a| a.kind == "system") {
        sys.cpu += (usage - attributed).max(0.0);
    }
    for a in &mut apps {
        a.cpu = a.cpu.min(100.0);
        a.gpu = a.gpu.min(100.0);
    }
    apps.sort_by(|a, b| b.memory.cmp(&a.memory).then_with(|| a.name.cmp(&b.name)));
    apps
}

pub fn thermal_state() -> &'static str {
    use objc2_foundation::{NSProcessInfo, NSProcessInfoThermalState as S};
    match NSProcessInfo::processInfo().thermalState() {
        S::Fair => "fair",
        S::Serious => "serious",
        S::Critical => "critical",
        _ => "nominal",
    }
}

/// Per-process rows for one app, biggest first.
pub fn processes_of(sample: &Sample, app_id: &str) -> Vec<ProcessInfo> {
    let mut users: HashMap<u32, String> = HashMap::new();
    let mut out: Vec<ProcessInfo> = sample
        .procs
        .iter()
        .filter(|p| p.ident.meta.id == app_id)
        .map(|p| ProcessInfo {
            pid: p.pid,
            start_time: p.start_ms,
            name: p.ident.name.clone(),
            path: p.ident.path.clone(),
            user: users.entry(p.uid).or_insert_with(|| proc::user_name(p.uid)).clone(),
            limited: p.limited,
            cpu: p.cpu,
            memory: p.memory,
            disk_read: p.disk_read,
            disk_write: p.disk_write,
            gpu: p.gpu,
            watts: p.watts,
            threads: p.threads,
            paused: p.paused,
        })
        .collect();
    out.sort_by(|a, b| b.memory.cmp(&a.memory).then(a.pid.cmp(&b.pid)));
    out
}

pub fn search(sample: &Sample, query: &str) -> Vec<SearchHit> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let pid: Option<i32> = q.parse().ok();
    let mut hits: Vec<(u8, &ProcRow)> = sample
        .procs
        .iter()
        .filter_map(|p| {
            if pid == Some(p.pid) {
                Some((0, p))
            } else if p.ident.name.to_lowercase().contains(&q) {
                Some((1, p))
            } else if p.ident.meta.name.to_lowercase().contains(&q) {
                Some((2, p))
            } else {
                None
            }
        })
        .collect();
    hits.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.memory.cmp(&a.1.memory)));
    hits.into_iter()
        .take(40)
        .map(|(_, p)| SearchHit {
            pid: p.pid,
            process: p.ident.name.clone(),
            memory: p.memory,
            cpu: p.cpu,
            limited: p.limited,
            app_id: p.ident.meta.id.clone(),
            app_name: p.ident.meta.name.clone(),
            app_path: p.ident.meta.path.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn interface_counters_wrap() {
        use super::counter_delta;
        assert_eq!(counter_delta(10, 30), 20);
        assert_eq!(counter_delta(u32::MAX as u64 - 9, 10), 20);
        assert_eq!(counter_delta(3_000_000_000, 5), 1_294_967_301);
        assert_eq!(counter_delta(1_000, 5), 0); // reset
        assert_eq!(counter_delta(10_000_000_000, 5), 0);
    }
}
