<script lang="ts">
  import type { Settings, TrayReading } from '../lib/types'
  import { api } from '../lib/api'
  import { store } from '../lib/store.svelte'
  import { ui } from '../lib/ui.svelte'
  import * as f from '../lib/format'
  import Header from '../lib/Header.svelte'
  import Segmented from '../lib/Segmented.svelte'
  import Switch from '../lib/Switch.svelte'
  const c = $derived(store.settings!)
  let bytes = $state<number | null>(null)
  const measure = () => api.historySize().then((n) => (bytes = n), () => {})
  $effect(() => void measure())
  const readings: [TrayReading, string][] = [['cpu', 'CPU'], ['memory', 'Memory'], ['gpu', 'GPU'], ['network', 'Network'], ['disk', 'Disk'], ['temperature', 'Temp'], ['battery', 'Battery']]
  function flip(r: TrayReading) { store.save({ trayReadings: readings.map(([k]) => k).filter((k) => (k === r ? !c.trayReadings.includes(k) : c.trayReadings.includes(k))) }) }
  type A = Settings['alerts']
  const setAlert = <K extends keyof A>(k: K, p: Partial<A[K]>) => store.save({ alerts: { ...c.alerts, [k]: { ...c.alerts[k], ...p } } })
</script>

{#snippet num(value: number, min: number, max: number, unit: string, set: (n: number) => void, label: string)}
  <label class="num"><input type="number" {value} {min} {max} aria-label={label} onchange={(e) => { const n = Math.min(max, Math.max(min, +e.currentTarget.value || min)); e.currentTarget.value = String(n); set(n) }} />{unit}</label>
{/snippet}

<Header title="Settings" />
<div class="page"><div class="col">
  <h2>Island</h2>
  <div class="row"><div><b>Show around the notch</b><p>Move the pointer to the camera to see it.</p></div><Switch label="Show around the notch" on={c.notchEnabled} set={(v) => store.save({ notchEnabled: v })} /></div>
  <div class="row" class:off={!c.notchEnabled}><div><b>Open without a click</b><p>Resting the pointer on the notch opens the full panel.</p></div><Switch label="Open without a click" on={c.notchOpenOnHover} set={(v) => store.save({ notchOpenOnHover: v })} /></div>

  <h2>Menu bar and Dock</h2>
  <div class="row"><div><b>Menu bar item</b></div><Switch label="Menu bar item" on={c.trayEnabled} set={(v) => store.save({ trayEnabled: v })} /></div>
  <div class="row" class:off={!c.trayEnabled}><div><b>Style</b></div><Segmented label="Menu bar style" value={c.trayStyle} options={[['icon', 'Icon only'], ['figure', 'Icon and figures']]} onchange={(v) => store.save({ trayStyle: v })} /></div>
  <div class="row" class:off={!c.trayEnabled || c.trayStyle === 'icon'}><div><b>Figures</b></div>
    <div class="chips">{#each readings as [k, t]}<button aria-pressed={c.trayReadings.includes(k)} onclick={() => flip(k)}>{t}</button>{/each}</div></div>
  <div class="row"><div><b>Dock icon</b><p>Without it, open Insideout from the notch or the menu bar.</p></div><Switch label="Dock icon" on={c.showDockIcon} set={(v) => store.save({ showDockIcon: v })} /></div>

  <h2>General</h2>
  <div class="row"><div><b>Open at login</b><p>History only covers the time Insideout is running.</p></div><Switch label="Open at login" on={c.launchAtLogin} set={(v) => store.save({ launchAtLogin: v })} /></div>
  <div class="row"><div><b>Appearance</b></div><Segmented label="Appearance" value={c.theme} options={[['system', 'System'], ['dark', 'Dark'], ['light', 'Light']]} onchange={(v) => store.save({ theme: v })} /></div>
  <div class="row"><div><b>Temperature</b></div><Segmented label="Temperature unit" value={c.temperatureUnit} options={[['c', '°C'], ['f', '°F']]} onchange={(v) => store.save({ temperatureUnit: v })} /></div>

  <h2>Alerts</h2>
  <div class="row"><div><b>Busy processor</b><p class="lim">An app above {@render num(c.alerts.cpu.percent, 5, 100, '%', (n) => setAlert('cpu', { percent: n }), 'Percent')} for {@render num(c.alerts.cpu.minutes, 1, 120, 'min', (n) => setAlert('cpu', { minutes: n }), 'Minutes')}</p></div><Switch label="Busy processor" on={c.alerts.cpu.on} set={(v) => setAlert('cpu', { on: v })} /></div>
  <div class="row"><div><b>Growing memory</b><p class="lim">An app grows by {@render num(c.alerts.memoryGrowth.gb, 1, 64, 'GB', (n) => setAlert('memoryGrowth', { gb: n }), 'Gigabytes')} in {@render num(c.alerts.memoryGrowth.minutes, 5, 720, 'min', (n) => setAlert('memoryGrowth', { minutes: n }), 'Minutes')}</p></div><Switch label="Growing memory" on={c.alerts.memoryGrowth.on} set={(v) => setAlert('memoryGrowth', { on: v })} /></div>
  <div class="row"><div><b>Heavy disk writes</b><p class="lim">An app writes {@render num(c.alerts.diskWrite.gb, 1, 500, 'GB', (n) => setAlert('diskWrite', { gb: n }), 'Gigabytes')} in {@render num(c.alerts.diskWrite.minutes, 5, 720, 'min', (n) => setAlert('diskWrite', { minutes: n }), 'Minutes')}</p></div><Switch label="Heavy disk writes" on={c.alerts.diskWrite.on} set={(v) => setAlert('diskWrite', { on: v })} /></div>
  <div class="row"><div><b>Heavy network use</b><p class="lim">An app moves {@render num(c.alerts.network.gb, 1, 500, 'GB', (n) => setAlert('network', { gb: n }), 'Gigabytes')} in {@render num(c.alerts.network.minutes, 5, 720, 'min', (n) => setAlert('network', { minutes: n }), 'Minutes')}</p></div><Switch label="Heavy network use" on={c.alerts.network.on} set={(v) => setAlert('network', { on: v })} /></div>
  <div class="row"><div><b>Low memory</b><p>Your Mac itself says it is running short.</p></div><Switch label="Low memory" on={c.alerts.pressure.on} set={(v) => setAlert('pressure', { on: v })} /></div>

  <h2>Your data</h2>
  <div class="row"><div><b>History</b><p>30 days, kept on this Mac{bytes === null ? '' : `, ${f.size(bytes)}`}. Insideout never goes online.</p></div>
    <div class="acts"><button class="btn" onclick={() => api.openDataDir().catch((e) => store.fail(e))}>Show in Finder</button>
    <button class="btn" onclick={() => (ui.ask = { title: 'Clear history?', body: 'Charts and per-app totals from before now are deleted. This can’t be undone.', verb: 'Clear history', danger: true, run: () => api.clearHistory().then(measure), done: 'History cleared' })}>Clear…</button></div></div>
  <p class="ver">Insideout {store.info?.appVersion}, on {store.info?.model} with {store.info?.chip}, macOS {store.info?.osVersion}</p>
</div></div>

<style>
  .page { flex: 1; overflow-y: auto; padding: 4px 20px 32px; }
  .col { max-width: 640px; margin: 0 auto; }
  h2 { font-size: 15px; letter-spacing: -0.012em; margin: 28px 0 4px; }
  .row { display: flex; align-items: center; justify-content: space-between; gap: 24px; min-height: 48px; padding: 9px 0; border-bottom: 1px solid var(--line); transition: opacity 0.15s; }
  .row.off { opacity: 0.45; }
  b { font-weight: 500; }
  .row p { font-size: 12.5px; color: var(--ink-3); }
  .lim { display: flex; align-items: center; gap: 5px; }
  .lim label { display: inline-flex; align-items: center; gap: 4px; }
  input[type='number'] { width: 42px; height: 21px; border: 0; border-radius: 5px; background: var(--active); text-align: center; color: var(--ink); appearance: textfield; -moz-appearance: textfield; }
  input::-webkit-inner-spin-button { display: none; }
  .chips { display: flex; flex-wrap: wrap; gap: 4px; justify-content: flex-end; }
  .chips button { height: 26px; padding: 0 10px; border-radius: 7px; font-size: 12px; font-weight: 500; color: var(--ink-3); box-shadow: inset 0 0 0 1px var(--line); }
  .chips button[aria-pressed='true'] { background: var(--active); color: var(--ink); }
  .acts { display: flex; gap: 8px; flex: none; }
  .ver { margin-top: 20px; font-size: 12px; color: var(--ink-3); }
</style>
