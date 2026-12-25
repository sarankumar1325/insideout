import { api } from './api'
import { store } from './store.svelte'
import type { Action, AppGroup, ProcessInfo } from './types'
import { mem, plural } from './format'

export interface MenuItem { label: string; danger?: boolean; run: () => void; sep?: boolean }
export interface Ask { title: string; body: string; verb: string; danger: boolean; run: () => Promise<unknown>; done?: string }

class UI {
  menu = $state.raw<{ x: number; y: number; items: MenuItem[] } | null>(null)
  ask = $state.raw<Ask | null>(null)
  palette = $state(false)
  share = $state(false)
}
export const ui = new UI()

const run = (id: string, a: Action) => () => api.appAction(id, a)

export function askQuit(a: Pick<AppGroup, 'id' | 'name' | 'memory' | 'processCount'>, force = false) {
  ui.ask = {
    title: `${force ? 'Force quit' : 'Quit'} ${a.name}?`,
    body: force
      ? `This stops ${plural(a.processCount, 'process', 'processes')} at once. Unsaved changes will be lost.`
      : `This closes ${plural(a.processCount, 'process', 'processes')} and frees about ${mem(a.memory)}. ${a.name} can still ask you to save.`,
    verb: force ? 'Force quit' : 'Quit', danger: force, run: run(a.id, force ? 'forceQuit' : 'quit'), done: `Asked ${a.name} to quit`,
  }
}
export function appMenu(e: MouseEvent, a: AppGroup) {
  e.preventDefault()
  e.stopPropagation()
  const items: MenuItem[] = []
  if (a.canQuit) {
    items.push({ label: 'Quit…', run: () => askQuit(a) })
    if (a.kind === 'app') items.push({ label: 'Restart…', run: () => (ui.ask = { title: `Restart ${a.name}?`, body: `${a.name} will quit and open again. It can still ask you to save.`, verb: 'Restart', danger: false, run: run(a.id, 'restart') }) })
    items.push(a.paused
      ? { label: 'Resume', run: () => void api.appAction(a.id, 'resume').catch((x) => store.fail(x)) }
      : { label: 'Pause…', run: () => (ui.ask = { title: `Pause ${a.name}?`, body: 'It stops using the processor and its windows freeze until you resume it. Calls and downloads in it will stop.', verb: 'Pause', danger: false, run: run(a.id, 'pause') }) })
    items.push({ label: 'Force quit…', danger: true, sep: true, run: () => askQuit(a, true) })
  }
  if (a.path) items.push({ label: 'Show in Finder', sep: a.canQuit, run: () => void api.reveal(a.path!).catch((x) => store.fail(x)) })
  if (items.length) openMenu(e, items)
}
export function processMenu(e: MouseEvent, p: ProcessInfo) {
  e.preventDefault()
  e.stopPropagation()
  const act = (action: Action, verb: string, body: string, danger = false) => ({
    label: `${verb}…`, danger, run: () => (ui.ask = { title: `${verb} ${p.name}?`, body, verb, danger, run: () => api.processAction(p.pid, p.startTime, action) }),
  })
  const items: MenuItem[] = p.limited ? [] : [
    act('quit', 'Quit', `Process ${p.pid} will be asked to stop. The app it belongs to may reload it.`),
    { ...act('forceQuit', 'Force quit', `Process ${p.pid} stops at once. Unsaved work in it will be lost.`, true) },
  ]
  items.push({ label: 'Copy process number', sep: true, run: () => void navigator.clipboard.writeText(String(p.pid)) })
  openMenu(e, items)
}
function openMenu(e: MouseEvent, items: MenuItem[]) {
  // A keyboard click has no pointer position, so hang the menu off the button.
  const r = (e.currentTarget as HTMLElement).getBoundingClientRect()
  const [x, y] = e.type === 'contextmenu' && e.clientX ? [e.clientX, e.clientY] : [r.right - 180, r.bottom + 4]
  ui.menu = { x: Math.max(8, Math.min(x, innerWidth - 196)), y: Math.min(y, innerHeight - items.length * 30 - 30), items }
}
