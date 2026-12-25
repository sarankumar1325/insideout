// Sample data for designing in a browser and for the website's live demo. Never bundled into the app.
import type { AppGroup, Metric, Range, Settings, Snapshot } from './types'

const GB = 1024 ** 3
const MB = 1024 ** 2
const names: [string, number, number, number][] = [
  ['Web Browser', 38, 6.8, 9], ['Code Editor', 14, 2.6, 6], ['Design Tool', 9, 1.7, 3.4], ['Team Chat', 5, 0.82, 0.7],
  ['Terminal', 11, 0.74, 4.2], ['Video Calls', 4, 0.52, 7], ['Music', 3, 0.41, 0.6], ['Notes', 2, 0.22, 0.1], ['Mail', 3, 0.31, 0.2],
  ['Calendar', 2, 0.14, 0], ['Finder', 1, 0.16, 0.1], ['Preview', 1, 0.09, 0],
]
const wob = (i: number, t: number, a = 1) => a * (0.5 * Math.sin(t / 7 + i * 2.1) + 0.3 * Math.sin(t / 2.3 + i) + 0.2 * Math.sin(t * 1.7 + i * 5))
const beat = () => Math.floor(Date.now() / 2000) % 5000 // shared by both demo frames, so their figures agree
let tick = beat()

function snap(ts = Date.now(), i = tick): Snapshot {
  const apps: AppGroup[] = names.map(([name, n, m, c], k) => ({
    id: `/Applications/${name}.app`, name, path: `/Applications/${name}.app`, kind: 'app', processCount: n, limited: false,
    cpu: Math.max(0, c * (1 + wob(k, i, 0.6))), memory: m * GB * (1 + wob(k, i, 0.02)), diskRead: Math.max(0, wob(k, i) * 9e5), diskWrite: Math.max(0, wob(k + 3, i) * 2e6 * (k < 5 ? 1 : 0.05)),
    netDown: k < 6 ? Math.max(0, 6e5 * (1 + wob(k, i, 1.4)) / (k + 1)) : 0, netUp: k < 6 ? Math.max(0, 9e4 * (1 + wob(k + 1, i, 1.4)) / (k + 1)) : 0,
    gpu: k < 6 ? Math.max(0, (7 - k) * (1 + wob(k, i, 0.8))) : 0, watts: Math.max(0, c * 0.22 * (1 + wob(k, i, 0.5))), threads: n * 14, cpuTimeSec: c * 900, paused: false, canQuit: name !== 'Finder',
  }))
  apps.push({ ...apps[0], id: 'tool:postgres', name: 'postgres', path: null, kind: 'tool', processCount: 7, memory: 180 * MB, cpu: 0.1, gpu: 0, watts: 0, netDown: 0, netUp: 0 })
  apps.push({ ...apps[0], id: 'system', name: 'macOS', path: null, kind: 'system', processCount: 412, memory: 2.4 * GB, cpu: 3.1, limited: true, canQuit: false, gpu: 2, watts: 0.4 })
  apps.sort((a, b) => b.memory - a.memory)
  const user = 22 + wob(1, i, 14), sys = 7 + wob(4, i, 4), used = (17.2 + wob(2, i, 0.7)) * GB
  return {
    ts, uptimeSec: 412000 + i * 2,
    cpu: { usage: user + sys, user, system: sys, load: [3.42, 3.1, 2.87], cores: Array.from({ length: 10 }, (_, c) => Math.max(2, Math.min(100, 34 + wob(c, i, 40) - c * 2))), processCount: 612, threadCount: 3480 },
    memory: { total: 24 * GB, used, app: 11.8 * GB, wired: 2.6 * GB, compressed: 2.8 * GB, cached: 5.1 * GB, free: 1.7 * GB, swapUsed: 0.6 * GB, swapTotal: 2 * GB, pressure: 'normal' },
    disk: { readBps: Math.max(0, 3e6 * (1 + wob(3, i, 1.3))), writeBps: Math.max(0, 5e6 * (1 + wob(6, i, 1.2))), total: 994e9, free: 193e9 },
    network: { downBps: Math.max(0, 2.6e6 * (1 + wob(5, i, 1.2))), upBps: Math.max(0, 3e5 * (1 + wob(7, i, 1.2))), todayDown: 4.2e9, todayUp: 6.1e8, iface: 'en0' },
    gpu: { usage: Math.max(0, 24 + wob(8, i, 16)), memory: 1.4 * GB },
    energy: { systemWatts: 11.4 + wob(2, i, 4), battery: { percent: 71, charging: false, onAc: false, watts: 11.4, cycles: 38, healthPct: 99, minutesLeft: 312, temperature: 31 } },
    thermal: { cpu: 58 + wob(1, i, 8), gpu: 52 + wob(3, i, 6), state: 'nominal' }, apps,
  }
}
let settings: Settings = {
  notchEnabled: true, notchOpenOnHover: false, trayEnabled: true, trayStyle: 'figure', trayReadings: ['cpu', 'memory'], showDockIcon: true, launchAtLogin: false,
  temperatureUnit: 'c', theme: (new URLSearchParams(location.search).get('theme') as 'dark') ?? 'dark', showSystemProcesses: false,
  alerts: { cpu: { on: true, percent: 50, minutes: 10 }, memoryGrowth: { on: true, gb: 1, minutes: 60 }, diskWrite: { on: true, gb: 20, minutes: 60 }, network: { on: false, gb: 5, minutes: 60 }, pressure: { on: true } },
}
let sound = [['Music', true, 20], ['Video Calls', true, 90], ['Web Browser', false, 100]].map(([n, p, v]) => ({ id: `/Applications/${n}.app`, name: n as string, path: `/Applications/${n}.app`, playing: p as boolean, volume: v as number, muted: false }))
const spans: Record<Range, number> = { live: 6e5, '12h': 432e5, '24h': 864e5, '7d': 6048e5, '30d': 2592e6 }

export function mock(cmd: string, a: Record<string, any> = {}): unknown {
  switch (cmd) {
    case 'get_static': return { chip: 'Apple M5', model: 'MacBook Air', osVersion: '26.7.3', coresTotal: 10, coresPerf: 4, coresEff: 6, gpuCores: 10, memoryTotal: 24 * GB, hasFans: false, appVersion: '0.1.0', dataDir: '~/Library/Application Support/app.insideout.local' }
    case 'get_snapshot': return snap()
    case 'get_recent': return Array.from({ length: 120 }, (_, i) => ({ ...snap(Date.now() - (120 - i) * 2000, tick - 120 + i), apps: [] }))
    case 'get_processes': { const g = snap().apps.find((x) => x.id === a.appId)!; return Array.from({ length: Math.min(g.processCount, 40) }, (_, i) => ({ pid: 4182 + i * 37, startTime: 1, name: i ? (i % 5 === 4 ? 'Network Service' : `${g.name} Helper (Renderer)`) : g.name, path: null, user: 'you', limited: g.id === 'system' && i % 3 === 0, cpu: g.cpu / (i + 2), memory: g.memory / (i + 2.6), diskRead: 0, diskWrite: g.diskWrite / (i + 2), gpu: 0, watts: g.watts / (i + 2), threads: 14, paused: false })) }
    case 'search': return snap().apps.filter((x) => (x.name + ' helper renderer').toLowerCase().includes(a.query.toLowerCase())).flatMap((x, k) => [0, 1].map((i) => ({ pid: 4182 + k * 91 + i, process: i ? `${x.name} Helper (Renderer)` : x.name, memory: x.memory / (3 + i), cpu: x.cpu / 3, limited: false, appId: x.id, appName: x.name, appPath: x.path })))
    case 'get_history': {
      const span = spans[a.range as Range], n = 300, to = Date.now(), from = to - span, m = a.metric as Metric
      const s = { cpu: [22, 7], memory: [16 * GB, 2.6 * GB], disk: [3e6, 5e6], network: [2e6, 3e5], gpu: [22, 0], energy: [10, 70], temperature: [56, 51] }[m]
      const pts = Array.from({ length: n }, (_, i) => { const spike = Math.exp(-(((i - 210) / 5) ** 2)); return { t: from + (span * i) / n, v: s[0] * Math.max(0.05, 1 + wob(1, i / 2, m === 'memory' || m === 'temperature' ? 0.12 : 0.7) + spike * (m === 'cpu' ? 1.8 : 0.3)), v2: m === 'gpu' ? null : s[1] * Math.max(0.05, 1 + wob(4, i / 2, 0.4)) } }).filter((_, i) => i < 90 || i > 118)
      return { metric: m, range: a.range, bucketMs: span / n, from, to, points: pts }
    }
    case 'get_history_apps': { const k = ({ cpu: 'cpu', memory: 'memory', disk: 'diskWrite', network: 'netDown', gpu: 'gpu', energy: 'watts', temperature: 'cpu' } as const)[a.metric as Metric]; return snap(0, Math.floor(a.from / 1e5)).apps.map((x) => ({ id: x.id, name: x.name, path: x.path, value: x[k] })).sort((x, y) => y.value - x.value).slice(0, 8) }
    case 'get_sensors': return { temps: [['CPU performance cores', 'CPU', 61], ['CPU efficiency cores', 'CPU', 54], ['GPU', 'GPU', 52], ['Memory', 'Memory', 47], ['Battery', 'Battery', 31], ['SSD', 'Storage', 38], ['Palm rest', 'Other', 29]].map(([name, group, celsius]) => ({ name, group, celsius })), fans: [], accessories: [{ name: 'AirPods Pro', kind: 'headphones', percent: 82, detail: 'Case 64%' }, { name: 'Magic Mouse', kind: 'mouse', percent: 18, detail: null }] }
    case 'get_projects': return [['storefront', 'node', [3000], 3.2, 0], ['api-gateway', 'bun', [8787, 9229], 0.8, 0], ['notebooks', 'python', [8888], 0, 1], ['old-landing', 'node', [5173], 0, 1]].map(([n, r, p, c, idle], i) => ({ id: `/Users/you/code/${n}`, name: n, path: `/Users/you/code/${n}`, memory: (620 - i * 120) * MB, cpu: c, idle: !!idle, servers: [{ pid: 900 + i, startTime: 1, runtime: r, command: `${r} dev`, ports: p, cpu: c, memory: (620 - i * 120) * MB, uptimeSec: 9000 * (i * 6 + 1), idle: !!idle }] }))
    case 'get_alerts': return [{ id: 2, ts: Date.now() - 24e5, rule: 'cpu', appId: '/Applications/Video Calls.app', appName: 'Video Calls', appPath: '/Applications/Video Calls.app', message: 'Video Calls used 58% of the processor for 10 minutes.' }, { id: 1, ts: Date.now() - 9e7, rule: 'memoryGrowth', appId: '/Applications/Web Browser.app', appName: 'Web Browser', appPath: '/Applications/Web Browser.app', message: 'Web Browser grew by 1.4 GB in an hour.' }]
    case 'get_settings': return settings
    case 'set_settings': settings = structuredClone(a.settings); fire('settings', settings); return settings
    case 'history_size': return 18.4e6
    case 'app_icon': return icon(a.path.split('/').pop().replace('.app', ''))
    case 'notch_state': parent.postMessage({ insideout: 'notch', ...a }, '*'); return
    case 'open_main': if (document.body.classList.contains('notch')) parent.postMessage({ insideout: 'page', page: a.page }, '*'); return
    case 'sound_set': sound = sound.map((x) => (x.id === a.appId ? { ...x, volume: a.volume, muted: a.muted } : x)); // falls through
    case 'sound_state': return { supported: true, error: null, outputDevice: 'MacBook Air Speakers', masterVolume: 62, apps: sound }
    case 'notch_geometry': return { hasNotch: true, width: 179, height: 32 }
    case 'save_png': return '~/Downloads/' + a.name
    default: return undefined
  }
}
// Plain stand-in icons, so no real product's artwork is used.
const G: Record<string, [string, string, string]> = {
  'Web Browser': ['#4d9bf5', '#1f5fc4', '<circle cx="32" cy="32" r="15"/><path d="M17 32h30M32 17c9 9 9 21 0 30M32 17c-9 9-9 21 0 30"/>'],
  'Code Editor': ['#3d424d', '#1c1f26', '<path d="m25 23-9 9 9 9M39 23l9 9-9 9"/>'],
  'Design Tool': ['#f2719b', '#c23a6b', '<path d="M20 44 24 33 40 17l7 7-16 16zM37 20l7 7"/>'],
  'Team Chat': ['#55c08a', '#22835a', '<path d="M17 21h30v20H31l-8 7v-7h-6z"/>'],
  Terminal: ['#34373d', '#121316', '<path d="m19 24 8 8-8 8M32 41h13"/>'],
  'Video Calls': ['#7f8bf0', '#4b55bd', '<path d="M16 23h21v18H16zM37 30l11-6v16l-11-6"/>'],
  Music: ['#f47a5c', '#c9422c', '<path d="M26 42V21l18-4v21"/><circle cx="22" cy="42" r="4"/><circle cx="40" cy="38" r="4"/>'],
  Notes: ['#f2c14e', '#cf9320', '<path d="M21 17h22v30H21zM26 25h12M26 32h12M26 39h7"/>'],
  Mail: ['#5ab4ea', '#2578b5', '<path d="M16 21h32v23H16zM16 22l16 13 16-13"/>'],
  Calendar: ['#e9eaec', '#b9bcc4', '<path stroke="#33363c" d="M18 20h28v26H18zM18 28h28M25 16v7M39 16v7"/>'],
  Finder: ['#6fb7e6', '#2f7fb8', '<path d="M17 19h12l4 5h14v21H17z"/>'],
  Preview: ['#9aa3b2', '#5d6675', '<circle cx="29" cy="29" r="11"/><path d="m37 37 10 10"/>'],
}
function icon(name: string) {
  const [a, b, d] = G[name] ?? ['#6b707a', '#3c4048', '<circle cx="32" cy="32" r="10"/>']
  return 'data:image/svg+xml,' + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><defs><linearGradient id="g" x2="0" y2="1"><stop stop-color="${a}"/><stop offset="1" stop-color="${b}"/></linearGradient></defs><rect x="5" y="5" width="54" height="54" rx="13.5" fill="url(#g)"/><g fill="none" stroke="#fff" stroke-width="3.4" stroke-linecap="round" stroke-linejoin="round">${d}</g></svg>`)
}
const subs: Record<string, ((p: unknown) => void)[]> = {}
const fire = (e: string, p: unknown) => subs[e]?.forEach((f) => f(p))
export function mockOn(e: string, fn: (p: unknown) => void) { (subs[e] ??= []).push(fn) }
;(window as any).fire = fire
setInterval(() => { tick = beat(); fire('snapshot', snap()) }, 2000)

// In the website demo the frame is the island's window, so the frame's edge stands in for native hover.
if (document.body.classList.contains('notch')) {
  const root = document.documentElement
  root.addEventListener('pointerenter', () => fire('notch:hover', true))
  root.addEventListener('pointerleave', () => fire('notch:hover', false))
}
addEventListener('message', (e) => {
  if (e.source !== parent || typeof e.data?.fire !== 'string') return
  fire(e.data.fire, e.data.payload)
})
