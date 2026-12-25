//! Mirrors `src/lib/types.ts`. Every field is serialised in camelCase, none are skipped.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppGroup {
    pub id: String,
    pub name: String,
    pub path: Option<String>,
    pub kind: &'static str,
    pub process_count: u32,
    pub limited: bool,
    pub cpu: f64,
    pub memory: u64,
    pub disk_read: f64,
    pub disk_write: f64,
    pub net_down: f64,
    pub net_up: f64,
    pub gpu: f64,
    pub watts: f64,
    pub threads: u32,
    pub cpu_time_sec: f64,
    pub paused: bool,
    pub can_quit: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProcessInfo {
    pub pid: i32,
    pub start_time: u64,
    pub name: String,
    pub path: Option<String>,
    pub user: String,
    pub limited: bool,
    pub cpu: f64,
    pub memory: u64,
    pub disk_read: f64,
    pub disk_write: f64,
    pub gpu: f64,
    pub watts: f64,
    pub threads: u32,
    pub paused: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Battery {
    pub percent: f64,
    pub charging: bool,
    pub on_ac: bool,
    pub watts: Option<f64>,
    pub cycles: Option<u32>,
    pub health_pct: Option<f64>,
    pub minutes_left: Option<u32>,
    pub temperature: Option<f64>,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Cpu {
    pub usage: f64,
    pub user: f64,
    pub system: f64,
    pub load: [f64; 3],
    pub cores: Vec<f64>,
    pub process_count: u32,
    pub thread_count: u32,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Memory {
    pub total: u64,
    pub used: u64,
    pub app: u64,
    pub wired: u64,
    pub compressed: u64,
    pub cached: u64,
    pub free: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    pub pressure: &'static str,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Disk {
    pub read_bps: f64,
    pub write_bps: f64,
    pub total: u64,
    pub free: u64,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Network {
    pub down_bps: f64,
    pub up_bps: f64,
    pub today_down: u64,
    pub today_up: u64,
    pub iface: Option<String>,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Gpu {
    pub usage: f64,
    pub memory: u64,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Energy {
    pub system_watts: Option<f64>,
    pub battery: Option<Battery>,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Thermal {
    pub cpu: Option<f64>,
    pub gpu: Option<f64>,
    pub state: &'static str,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub ts: u64,
    pub uptime_sec: u64,
    pub cpu: Cpu,
    pub memory: Memory,
    pub disk: Disk,
    pub network: Network,
    pub gpu: Gpu,
    pub energy: Energy,
    pub thermal: Thermal,
    pub apps: Vec<AppGroup>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StaticInfo {
    pub chip: String,
    pub model: String,
    pub os_version: String,
    pub cores_total: u32,
    pub cores_perf: u32,
    pub cores_eff: u32,
    pub gpu_cores: Option<u32>,
    pub memory_total: u64,
    pub has_fans: bool,
    pub app_version: String,
    pub data_dir: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct HistoryPoint {
    pub t: u64,
    pub v: f64,
    pub v2: Option<f64>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct History {
    pub metric: String,
    pub range: String,
    pub bucket_ms: u64,
    pub from: u64,
    pub to: u64,
    pub points: Vec<HistoryPoint>,
}

#[derive(Serialize, Clone, Debug)]
pub struct HistoryApp {
    pub id: String,
    pub name: String,
    pub path: Option<String>,
    pub value: f64,
}

#[derive(Serialize, Clone, Debug)]
pub struct TempSensor {
    pub name: String,
    pub group: &'static str,
    pub celsius: f64,
}

#[derive(Serialize, Clone, Debug)]
pub struct Fan {
    pub name: String,
    pub rpm: f64,
    pub min: f64,
    pub max: f64,
}

#[derive(Serialize, Clone, Debug)]
pub struct Accessory {
    pub name: String,
    pub kind: &'static str,
    pub percent: f64,
    pub detail: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Sensors {
    pub temps: Vec<TempSensor>,
    pub fans: Vec<Fan>,
    pub accessories: Vec<Accessory>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DevServer {
    pub pid: i32,
    pub start_time: u64,
    pub runtime: String,
    pub command: String,
    pub ports: Vec<u16>,
    pub cpu: f64,
    pub memory: u64,
    pub uptime_sec: u64,
    pub idle: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub path: String,
    pub memory: u64,
    pub cpu: f64,
    pub idle: bool,
    pub servers: Vec<DevServer>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub pid: i32,
    pub process: String,
    pub memory: u64,
    pub cpu: f64,
    pub limited: bool,
    pub app_id: String,
    pub app_name: String,
    pub app_path: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Alert {
    pub id: i64,
    pub ts: u64,
    pub rule: String,
    pub app_id: Option<String>,
    pub app_name: Option<String>,
    pub app_path: Option<String>,
    pub message: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub notch_enabled: bool,
    pub notch_open_on_hover: bool,
    pub tray_enabled: bool,
    pub tray_style: String,
    pub tray_readings: Vec<String>,
    pub show_dock_icon: bool,
    pub launch_at_login: bool,
    pub temperature_unit: String,
    pub theme: String,
    pub show_system_processes: bool,
    pub alerts: AlertSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            notch_enabled: true,
            notch_open_on_hover: false,
            tray_enabled: true,
            tray_style: "figure".into(),
            tray_readings: vec!["cpu".into(), "memory".into()],
            show_dock_icon: true,
            launch_at_login: false,
            temperature_unit: "c".into(),
            theme: "dark".into(),
            show_system_processes: false,
            alerts: AlertSettings::default(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AlertSettings {
    pub cpu: CpuRule,
    pub memory_growth: GrowthRule,
    pub disk_write: DiskRule,
    pub network: NetRule,
    pub pressure: PressureRule,
}

macro_rules! rule {
    ($name:ident { $($field:ident : $ty:ty = $val:expr),* }) => {
        #[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
        #[serde(default)]
        pub struct $name { $(pub $field: $ty),* }
        impl Default for $name { fn default() -> Self { $name { $($field: $val),* } } }
    };
}
rule!(CpuRule { on: bool = true, percent: f64 = 50.0, minutes: f64 = 10.0 });
rule!(GrowthRule { on: bool = true, gb: f64 = 1.0, minutes: f64 = 60.0 });
rule!(DiskRule { on: bool = true, gb: f64 = 20.0, minutes: f64 = 60.0 });
rule!(NetRule { on: bool = false, gb: f64 = 5.0, minutes: f64 = 60.0 });
rule!(PressureRule { on: bool = true });

#[derive(Serialize, Clone, Debug)]
pub struct NotchGeometry {
    #[serde(rename = "hasNotch")]
    pub has_notch: bool,
    pub width: f64,
    pub height: f64,
}
