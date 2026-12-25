import type {
  Action, Alert, Fan, History, HistoryApp, Metric, NotchGeometry, NotchState, Page, ProcessInfo, Project, Range,
  SearchHit, Sensors, Settings, Snapshot, SoundState, StaticInfo,
} from './types'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'

export const inTauri = '__TAURI_INTERNALS__' in window

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (inTauri) return invoke<T>(cmd, args)
  // Sample data, for designing in a browser and for the live demo on the website. Dropped from app builds.
  if (import.meta.env.DEV || import.meta.env.VITE_DEMO) return (await import('./mock')).mock(cmd, args) as T
  throw 'Insideout has to run as an app.'
}

export const api = {
  static: () => call<StaticInfo>('get_static'),
  snapshot: () => call<Snapshot>('get_snapshot'),
  recent: () => call<Snapshot[]>('get_recent'),
  processes: (appId: string) => call<ProcessInfo[]>('get_processes', { appId }),
  search: (query: string) => call<SearchHit[]>('search', { query }),
  history: (metric: Metric, range: Range) => call<History>('get_history', { metric, range }),
  historyApps: (metric: Metric, from: number, to: number) =>
    call<HistoryApp[]>('get_history_apps', { metric, from: Math.round(from), to: Math.round(to) }),
  sensors: () => call<Sensors>('get_sensors'),
  projects: () => call<Project[]>('get_projects'),
  icon: (path: string) => call<string>('app_icon', { path }),
  appAction: (appId: string, action: Action) => call<void>('app_action', { appId, action }),
  processAction: (pid: number, startTime: number, action: Action) => call<void>('process_action', { pid, startTime, action }),
  alerts: () => call<Alert[]>('get_alerts'),
  clearAlerts: () => call<void>('clear_alerts'),
  settings: () => call<Settings>('get_settings'),
  setSettings: (settings: Settings) => call<Settings>('set_settings', { settings }),
  clearHistory: () => call<void>('clear_history'),
  historySize: () => call<number>('history_size'),
  openDataDir: () => call<void>('open_data_dir'),
  reveal: (path: string) => call<void>('reveal', { path }),
  copyPng: (base64: string) => call<void>('copy_png', { base64 }),
  savePng: (base64: string, name: string) => call<string>('save_png', { base64, name }),
  setView: (page: Page | null) => call<void>('set_view', { page }),
  openMain: (page: Page | null) => call<void>('open_main', { page }),
  notchGeometry: () => call<NotchGeometry>('notch_geometry'),
  notchState: (state: NotchState, width: number, height: number) => call<void>('notch_state', { state, width, height }),
  sound: () => call<SoundState>('sound_state'),
  setSound: (appId: string, volume: number, muted: boolean) => call<SoundState>('sound_set', { appId, volume, muted }),
  quit: () => call<void>('quit_app'),
}

type Events = {
  snapshot: Snapshot; navigate: Page; settings: Settings; alert: Alert
  'notch:hover': boolean; 'notch:toggle': null; 'notch:dismiss': null
}
export function on<K extends keyof Events>(event: K, fn: (payload: Events[K]) => void): void {
  if (inTauri) void listen<Events[K]>(event, (e) => fn(e.payload), { target: getCurrentWebviewWindow().label })
  else if (import.meta.env.DEV || import.meta.env.VITE_DEMO) void import('./mock').then((m) => m.mockOn(event, fn as (p: unknown) => void))
}
export type { Fan }
