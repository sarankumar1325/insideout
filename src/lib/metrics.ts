import type { Metric, Settings, Snapshot } from './types'
import * as f from './format'

export interface MetricDef {
  key: Metric
  title: string
  unit: (n: number) => string
  series: [string, string | null]
  stacked?: boolean
  /** Fixed top of the axis, when the metric has a real ceiling. */
  max?: (s: Snapshot) => number
}
export const METRICS: Record<Metric, MetricDef> = {
  cpu: { key: 'cpu', title: 'CPU', unit: f.share, series: ['User', 'System'], stacked: true, max: () => 100 },
  memory: { key: 'memory', title: 'Memory', unit: f.mem, series: ['In use', 'Compressed'], max: (s) => s.memory.total },
  disk: { key: 'disk', title: 'Disk', unit: f.rate, series: ['Read', 'Write'] },
  network: { key: 'network', title: 'Network', unit: f.rate, series: ['Down', 'Up'] },
  gpu: { key: 'gpu', title: 'GPU', unit: f.share, series: ['Busy', null], max: () => 100 },
  energy: { key: 'energy', title: 'Energy', unit: f.watts, series: ['Power', null] },
  temperature: { key: 'temperature', title: 'Temperature', unit: (n) => f.temp(n), series: ['CPU', 'GPU'] },
}
export const READINGS: Metric[] = ['cpu', 'memory', 'gpu', 'network', 'disk', 'energy']

/** Headline figure for a metric: value and unit apart, so the unit can sit back. */
export function headline(m: Metric, s: Snapshot, settings?: Settings | null): [string, string] {
  switch (m) {
    case 'cpu': return [s.cpu.usage.toFixed(0), '%']
    case 'memory': return f.memParts(s.memory.used)
    case 'disk': return f.rateParts(s.disk.readBps + s.disk.writeBps)
    case 'network': return f.rateParts(s.network.downBps)
    case 'gpu': return [s.gpu.usage.toFixed(0), '%']
    case 'energy': {
      if (s.energy.systemWatts !== null) return [s.energy.systemWatts.toFixed(1), 'W']
      return s.energy.battery ? [s.energy.battery.percent.toFixed(0), '%'] : ['–', '']
    }
    case 'temperature': return s.thermal.cpu === null ? ['–', ''] : [f.temp(s.thermal.cpu, settings?.temperatureUnit), '']
  }
}

export interface Verdict { level: 'good' | 'warn' | 'crit'; title: string; detail: string; appId: string | null; page: Metric }
/** One plain sentence about the Mac, and the app to look at when something is off. */
export function verdict(s: Snapshot): Verdict {
  const apps = s.apps.filter((a) => a.kind !== 'system')
  const top = (k: 'memory' | 'cpu') => apps.reduce<(typeof apps)[number] | null>((b, a) => (!b || a[k] > b[k] ? a : b), null)
  const mem = top('memory'), cpu = top('cpu')
  const memLine = mem ? `${mem.name} holds the most, ${f.mem(mem.memory)}.` : ''
  if (s.memory.pressure !== 'normal')
    return { level: s.memory.pressure === 'critical' ? 'crit' : 'warn', title: 'Your Mac is short on memory', detail: `${memLine} Quit it if you don’t need it.`, appId: mem?.id ?? null, page: 'memory' }
  if (s.cpu.usage > 85 && cpu)
    return { level: 'warn', title: `${cpu.name} is keeping the processor busy`, detail: `It is using ${f.share(cpu.cpu)} of the whole machine.`, appId: cpu.id, page: 'cpu' }
  if (s.thermal.state === 'serious' || s.thermal.state === 'critical')
    return { level: s.thermal.state === 'critical' ? 'crit' : 'warn', title: 'Your Mac is running hot', detail: cpu ? `${cpu.name} is the busiest app right now.` : 'It may slow down to cool off.', appId: cpu?.id ?? null, page: 'cpu' }
  if (s.disk.free < s.disk.total * 0.05)
    return { level: 'warn', title: 'Your disk is almost full', detail: `${f.size(s.disk.free)} left of ${f.size(s.disk.total)}.`, appId: null, page: 'disk' }
  return { level: 'good', title: 'Your Mac is running well', detail: memLine, appId: mem?.id ?? null, page: 'memory' }
}
