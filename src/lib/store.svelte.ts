import { api, on } from './api'
import type { Alert, AppGroup, HistoryPoint, Metric, Page, Settings, Snapshot, StaticInfo } from './types'

const KEEP = 300 // ten minutes at two seconds a tick

class Store {
  snap = $state.raw<Snapshot | null>(null)
  recent = $state.raw<Snapshot[]>([])
  info = $state.raw<StaticInfo | null>(null)
  settings = $state.raw<Settings | null>(null)
  alerts = $state.raw<Alert[]>([])
  page = $state<Page>('overview')
  /** An app that search or an alert asked a list to open. */
  focusApp = $state<string | null>(null)
  error = $state<string | null>(null)

  async start() {
    on('snapshot', (s) => this.push(s))
    on('settings', (s) => (this.settings = s))
    const [recent, snap, info, settings] = await Promise.all([api.recent(), api.snapshot(), api.static(), api.settings()])
    const live = this.recent
    this.recent = [...recent, ...live.filter((s) => s.ts > (recent.at(-1)?.ts ?? 0))].slice(-KEEP)
    this.snap ??= snap
    this.info = info
    this.settings = settings
  }
  /** Catch up after a spell without events. */
  async refresh() {
    const [recent, snap] = await Promise.all([api.recent(), api.snapshot()])
    if (snap.ts >= (this.snap?.ts ?? 0)) { this.recent = recent; this.snap = snap }
  }
  push(s: Snapshot) {
    this.snap = s
    this.recent = [...this.recent.slice(1 - KEEP), { ...s, apps: [] }]
  }
  async save(patch: Partial<Settings>) {
    if (!this.settings) return
    const before = this.settings
    this.settings = { ...before, ...patch }
    try { this.settings = await api.setSettings(this.settings) }
    catch (e) { this.settings = before; this.fail(e) }
  }
  #timer = 0
  fail(e: unknown) { this.say(String(e)) }
  say(message: string) {
    this.error = message
    clearTimeout(this.#timer)
    this.#timer = window.setTimeout(() => (this.error = null), 5000)
  }
}
export const store = new Store()

/** The two series a metric plots, matching the history format. */
export function pointOf(metric: Metric, s: Snapshot): [number | null, number | null] {
  switch (metric) {
    case 'cpu': return [s.cpu.user, s.cpu.system]
    case 'memory': return [s.memory.used, s.memory.compressed]
    case 'disk': return [s.disk.readBps, s.disk.writeBps]
    case 'network': return [s.network.downBps, s.network.upBps]
    case 'gpu': return [s.gpu.usage, null]
    case 'energy': return [s.energy.systemWatts, null]
    case 'temperature': return [s.thermal.cpu, s.thermal.gpu]
  }
}
export function livePoints(metric: Metric, recent: Snapshot[]): HistoryPoint[] {
  const out: HistoryPoint[] = []
  for (const s of recent) {
    const [v, v2] = pointOf(metric, s)
    if (v !== null) out.push({ t: s.ts, v, v2 })
  }
  return out
}
export function valueOf(metric: Metric, a: AppGroup): number {
  switch (metric) {
    case 'cpu': case 'temperature': return a.cpu
    case 'memory': return a.memory
    case 'disk': return a.diskRead + a.diskWrite
    case 'network': return a.netDown + a.netUp
    case 'gpu': return a.gpu
    case 'energy': return a.watts
  }
}
