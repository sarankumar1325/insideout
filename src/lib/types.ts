// Shared contract. Rust serialises to these exact shapes (camelCase).
// Bytes are bytes, rates are bytes/second, times are unix milliseconds.
// Every percentage is 0..100. App CPU is a share of the WHOLE machine, so apps sum to cpu.usage.

export type Pressure = 'normal' | 'warning' | 'critical'
export type Metric = 'cpu' | 'memory' | 'disk' | 'network' | 'gpu' | 'energy' | 'temperature'
export type Range = 'live' | '12h' | '24h' | '7d' | '30d'
export type Page =
  | 'overview' | 'cpu' | 'memory' | 'disk' | 'network' | 'gpu' | 'energy'
  | 'sensors' | 'sound' | 'projects' | 'settings'

export interface AppGroup {
  id: string              // stable across ticks and restarts: bundle path, or "tool:<name>", or "system"
  name: string
  path: string | null     // .app bundle path when there is one
  kind: 'app' | 'tool' | 'system'
  processCount: number
  limited: boolean        // true when some processes could not be read (root)
  cpu: number
  memory: number          // phys_footprint sum
  diskRead: number
  diskWrite: number
  netDown: number
  netUp: number
  gpu: number
  watts: number
  threads: number
  cpuTimeSec: number
  paused: boolean
  canQuit: boolean        // false for system, for Insideout itself, Finder, Dock, WindowServer...
}

export interface ProcessInfo {
  pid: number
  startTime: number       // ms, guards against pid reuse
  name: string
  path: string | null
  user: string
  limited: boolean        // figures unavailable
  cpu: number
  memory: number
  diskRead: number
  diskWrite: number
  gpu: number
  watts: number
  threads: number
  paused: boolean
}

export interface Battery {
  percent: number
  charging: boolean
  onAc: boolean
  watts: number | null    // positive = drawing from battery, negative = charging
  cycles: number | null
  healthPct: number | null
  minutesLeft: number | null
  temperature: number | null
}

export interface Snapshot {
  ts: number
  uptimeSec: number
  cpu: { usage: number; user: number; system: number; load: [number, number, number]; cores: number[]; processCount: number; threadCount: number }
  memory: { total: number; used: number; app: number; wired: number; compressed: number; cached: number; free: number; swapUsed: number; swapTotal: number; pressure: Pressure }
  disk: { readBps: number; writeBps: number; total: number; free: number }
  network: { downBps: number; upBps: number; todayDown: number; todayUp: number; iface: string | null }
  gpu: { usage: number; memory: number }
  energy: { systemWatts: number | null; battery: Battery | null }
  thermal: { cpu: number | null; gpu: number | null; state: 'nominal' | 'fair' | 'serious' | 'critical' }
  apps: AppGroup[]        // sorted by memory desc, includes the "system" group
}

export interface StaticInfo {
  chip: string            // "Apple M5"
  model: string           // "MacBook Air"
  osVersion: string
  coresTotal: number
  coresPerf: number
  coresEff: number
  gpuCores: number | null
  memoryTotal: number
  hasFans: boolean
  appVersion: string
  dataDir: string
}

export interface HistoryPoint { t: number; v: number; v2: number | null } // avg over the bucket, null-free gaps are simply missing points
export interface History { metric: Metric; range: Range; bucketMs: number; from: number; to: number; points: HistoryPoint[] }
// v / v2 by metric: cpu user%/system% ; memory used bytes/compressed bytes ; disk read/write bps ;
// network down/up bps ; gpu %/null ; energy watts/battery percent ; temperature cpu C/gpu C

export interface HistoryApp { id: string; name: string; path: string | null; value: number } // average in the metric's unit

export interface TempSensor { name: string; group: 'CPU' | 'GPU' | 'Memory' | 'Battery' | 'Storage' | 'Other'; celsius: number }
export interface Fan { name: string; rpm: number; min: number; max: number }
export interface Accessory { name: string; kind: 'headphones' | 'mouse' | 'keyboard' | 'trackpad' | 'other'; percent: number; detail: string | null }
export interface Sensors { temps: TempSensor[]; fans: Fan[]; accessories: Accessory[] }

export interface DevServer { pid: number; startTime: number; runtime: string; command: string; ports: number[]; cpu: number; memory: number; uptimeSec: number; idle: boolean }
export interface Project { id: string; name: string; path: string; memory: number; cpu: number; idle: boolean; servers: DevServer[] }

export interface SearchHit { pid: number; process: string; memory: number; cpu: number; limited: boolean; appId: string; appName: string; appPath: string | null }

export interface Alert { id: number; ts: number; rule: AlertRule; appId: string | null; appName: string | null; appPath: string | null; message: string }
export type AlertRule = 'cpu' | 'memoryGrowth' | 'diskWrite' | 'network' | 'pressure'

export type TrayReading = 'cpu' | 'memory' | 'gpu' | 'network' | 'disk' | 'temperature' | 'battery'
export interface Settings {
  notchEnabled: boolean
  notchOpenOnHover: boolean      // false = hover peeks, click opens
  trayEnabled: boolean
  trayStyle: 'icon' | 'figure'
  trayReadings: TrayReading[]
  showDockIcon: boolean
  launchAtLogin: boolean
  temperatureUnit: 'c' | 'f'
  theme: 'system' | 'dark' | 'light'
  showSystemProcesses: boolean
  alerts: {
    cpu: { on: boolean; percent: number; minutes: number }        // of whole machine
    memoryGrowth: { on: boolean; gb: number; minutes: number }
    diskWrite: { on: boolean; gb: number; minutes: number }
    network: { on: boolean; gb: number; minutes: number }
    pressure: { on: boolean }
  }
}

export interface SoundApp { id: string; name: string; path: string | null; playing: boolean; volume: number; muted: boolean } // volume 0..100
export interface SoundState { supported: boolean; error: string | null; outputDevice: string | null; masterVolume: number | null; apps: SoundApp[] }

export interface NotchGeometry { hasNotch: boolean; width: number; height: number } // points
export type NotchState = 'rest' | 'peek' | 'open'
export type Action = 'quit' | 'forceQuit' | 'restart' | 'pause' | 'resume'
