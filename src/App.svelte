<script lang="ts">
  import type { Metric, Page } from './lib/types'
  import { api, on } from './lib/api'
  import { store } from './lib/store.svelte'
  import { ui } from './lib/ui.svelte'
  import { drawCard, png } from './lib/card'
  import * as f from './lib/format'
  import Icon from './lib/Icon.svelte'
  import Overlays from './lib/Overlays.svelte'
  import Palette from './lib/Palette.svelte'
  import Share from './lib/Share.svelte'
  import Overview from './pages/Overview.svelte'
  import MetricPage from './pages/Metric.svelte'
  import Sensors from './pages/Sensors.svelte'
  import Sound from './pages/Sound.svelte'
  import Projects from './pages/Projects.svelte'
  import Settings from './pages/Settings.svelte'

  const NAV: { page: Page; title: string; key?: string }[] = [
    { page: 'overview', title: 'Overview', key: '1' }, { page: 'cpu', title: 'CPU', key: '2' }, { page: 'memory', title: 'Memory', key: '3' },
    { page: 'disk', title: 'Disk', key: '4' }, { page: 'network', title: 'Network', key: '5' }, { page: 'gpu', title: 'GPU', key: '6' },
    { page: 'energy', title: 'Energy', key: '7' }, { page: 'sensors', title: 'Sensors', key: '8' }, { page: 'sound', title: 'Sound', key: '9' },
    { page: 'projects', title: 'Projects' }, { page: 'settings', title: 'Settings', key: ',' },
  ]
  const METRIC = ['cpu', 'memory', 'disk', 'network', 'gpu', 'energy']
  const s = $derived(store.snap)
  const side = $derived.by((): Partial<Record<Page, string>> => s ? {
    cpu: f.pct(s.cpu.usage), memory: f.mem(s.memory.used), disk: f.size(s.disk.free), network: f.rate(s.network.downBps), gpu: f.pct(s.gpu.usage),
    energy: s.energy.battery ? f.pct(s.energy.battery.percent) : '', sensors: s.thermal.cpu === null ? '' : f.temp(s.thermal.cpu, store.settings?.temperatureUnit),
  } : {})

  const scheme = matchMedia('(prefers-color-scheme: light)')
  let sysLight = $state(scheme.matches)
  scheme.addEventListener('change', (e) => (sysLight = e.matches))
  $effect.pre(() => {
    const t = store.settings?.theme ?? 'dark'
    document.documentElement.dataset.theme = t === 'system' ? (sysLight ? 'light' : 'dark') : t
  })
  // macOS marks the page hidden when the window is fully covered. Saying so lets the sampler slow down.
  let shown = $state(!document.hidden)
  $effect(() => { void api.setView(shown ? store.page : null).catch(() => {}) })
  function seen() {
    shown = !document.hidden
    if (shown) void store.refresh().catch(() => {})
  }

  let failed = $state<string | null>(null)
  on('navigate', (p) => (store.page = p))
  on('alert', (a) => (store.alerts = [a, ...store.alerts].slice(0, 50)))
  store.start().then(() => document.fonts.ready).catch((e) => (failed = String(e)))
    .finally(() => requestAnimationFrame(() => void api.openMain(null).catch(() => {})))

  async function copyBoard() {
    if (!store.snap || !store.info) return
    const cv = document.createElement('canvas')
    drawCard(cv, store.snap, store.recent, store.info, document.documentElement.dataset.theme === 'light')
    try { await api.copyPng(png(cv)); store.say('Copied the dashboard') } catch (e) { store.fail(e) }
  }
  function key(e: KeyboardEvent) {
    if (!e.metaKey) return
    const k = e.key.toLowerCase()
    const nav = NAV.find((n) => n.key === e.key)
    if (nav && !e.shiftKey && !e.altKey) { store.page = nav.page; ui.palette = false }
    else if (k === 'f' || k === 'k') ui.palette = !ui.palette
    else if (k === 'e') ui.share = true
    else if (k === 'c' && e.shiftKey) void copyBoard()
    else if (e.code === 'KeyP' && e.altKey) void store.save({ showSystemProcesses: !store.settings?.showSystemProcesses })
    else return
    e.preventDefault()
  }
</script>
<svelte:document onvisibilitychange={seen} />
<svelte:window onkeydown={key} oncontextmenu={(e) => e.preventDefault()} />

{#snippet item(n: (typeof NAV)[number])}
  <button class="nav" aria-current={store.page === n.page ? 'page' : undefined} onclick={() => (store.page = n.page)}>
    <Icon name={n.page as 'cpu'} /><span>{n.title}</span><small class="num">{side[n.page] ?? ''}</small>{#if n.key}<kbd>⌘{n.key}</kbd>{/if}
  </button>
{/snippet}

<div class="shell">
  <nav data-tauri-drag-region aria-label="Pages">
    <div class="lights" data-tauri-drag-region></div>
    <button class="find" onclick={() => (ui.palette = true)}><Icon name="search" size={14} />Find<kbd>⌘F</kbd></button>
    {@render item(NAV[0])}
    <h2>Readings</h2>
    {#each NAV.slice(1, 7) as n}{@render item(n)}{/each}
    <h2>This Mac</h2>
    {#each NAV.slice(7, 10) as n}{@render item(n)}{/each}
    <div class="gap" data-tauri-drag-region></div>
    {@render item(NAV[10])}
  </nav>
  <main>
    {#if s && store.settings}
      {#if store.page === 'overview'}<Overview />
      {:else if METRIC.includes(store.page)}{#key store.page}<MetricPage metric={store.page as Metric} />{/key}
      {:else if store.page === 'sensors'}<Sensors />
      {:else if store.page === 'sound'}<Sound />
      {:else if store.page === 'projects'}<Projects />
      {:else}<Settings />{/if}
    {:else if failed}<p class="failed">Insideout could not read this Mac. {failed}</p>{/if}
  </main>
</div>
<Overlays />
{#if ui.palette}<Palette pages={NAV} />{/if}
{#if ui.share && s && store.info}<Share />{/if}

<style>
  .shell { display: grid; grid-template-columns: 212px minmax(0, 1fr); height: 100%; }
  nav { display: flex; flex-direction: column; gap: 1px; padding: 0 10px 10px; min-height: 0; }
  .lights { height: 50px; flex: none; }
  nav h2 { font-size: 12px; font-weight: 500; color: var(--ink-4); padding: 16px 8px 5px; pointer-events: none; }
  .gap { flex: 1; }
  .nav, .find { display: flex; align-items: center; gap: 9px; height: 28px; padding: 0 8px; border-radius: 7px; color: var(--ink-2); font-weight: 500; flex: none; }
  .nav :global(svg) { color: var(--ink-3); }
  .nav small { margin-left: auto; font-size: 12px; font-weight: 450; color: var(--ink-3); }
  .nav kbd { display: none; }
  .nav:hover { background: var(--hover); color: var(--ink); }
  .nav:hover:has(kbd) small { display: none; }
  .nav:hover kbd { display: inline-grid; margin-left: auto; }
  .nav[aria-current] { background: var(--active); color: var(--ink); }
  .nav[aria-current] :global(svg) { color: var(--ink); }
  .find { margin-bottom: 10px; color: var(--ink-3); box-shadow: inset 0 0 0 1px var(--line); }
  .find:hover { background: var(--hover); color: var(--ink-2); }
  .find kbd { margin-left: auto; margin-right: -4px; box-shadow: none; }
  main { display: flex; flex-direction: column; margin: 8px 8px 8px 0; min-width: 0; min-height: 0; border-radius: 12px; background: var(--panel); box-shadow: 0 0 0 1px var(--line); overflow: hidden; }
  .failed { margin: auto; color: var(--ink-3); max-width: 44ch; text-align: center; }
</style>
