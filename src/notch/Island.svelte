<script lang="ts">
  import { onMount } from 'svelte'
  import { api, inTauri, on } from '../lib/api'
  import { livePoints, store, valueOf } from '../lib/store.svelte'
  import { headline, METRICS, READINGS, verdict } from '../lib/metrics'
  import type { Metric, NotchGeometry, NotchState, Page, Project } from '../lib/types'
  import * as f from '../lib/format'
  import AppIcon from '../lib/AppIcon.svelte'
  import Icon from '../lib/Icon.svelte'
  import Spark from '../lib/Spark.svelte'
  import { outline, spring, type Box } from './spring'

  const OPEN_W = 620, OPEN_H = 336, EAR = 74, PAD = 24
  let geo = $state.raw<NotchGeometry>({ hasNotch: true, width: 179, height: 32 })
  let mode = $state<NotchState>('rest')
  let inside = false
  let shape = $state<SVGPathElement>()
  let clip = $state<HTMLDivElement>()
  let W = $state(innerWidth)

  const s = $derived(store.snap)
  const bar = $derived(geo.hasNotch ? geo.height : 30)
  const boxes = $derived<Record<NotchState, Box>>({
    // A hair inside the real notch, so nothing shows at rest.
    rest: geo.hasNotch ? { w: geo.width - 2, h: geo.height - 1, r: 9, e: 0 } : { w: 150, h: 4, r: 3, e: 0 },
    peek: { w: geo.width + EAR * 2, h: bar + 3, r: 13, e: 7 },
    open: { w: OPEN_W, h: OPEN_H, r: 30, e: 11 },
  })
  const windows = $derived<Record<NotchState, [number, number]>>({
    rest: [geo.width, geo.height],
    peek: [geo.width + EAR * 2 + PAD * 2, bar + 14],
    open: [OPEN_W + PAD * 2, OPEN_H + 28],
  })
  let last: Box = { w: 0, h: 0, r: 0, e: 0 }
  function paint(b: Box) {
    last = { ...b }
    const d = outline(W / 2, b)
    shape?.setAttribute('d', d)
    if (clip) clip.style.clipPath = `path('${d}')`
  }
  const sp = spring({ w: 177, h: 31, r: 9, e: 0 }, paint)
  $effect(() => { void W; paint(last) })

  let turn = 0
  async function go(next: NotchState) {
    if (next === mode) return
    const mine = ++turn, prev = mode
    // The island hears nothing while it rests, so catch up as it wakes.
    if (prev === 'rest') void store.refresh().catch(() => {})
    const growing = next === 'open' || prev === 'rest'
    // Grow the window before the shape, and shrink it only after. The shape never meets the window edge.
    if (growing) await api.notchState(next, ...windows[next])
    if (mine !== turn) return
    mode = next
    const done = growing ? undefined : () => { if (mine === turn) void api.notchState(next, ...windows[next]) }
    if (next === 'open') { sp.to(boxes.open, 260, 25); void loadProjects() }
    else if (next === 'peek') sp.to(boxes.peek, 420, 32)
    else sp.to(boxes.rest, 420, 42, done)
  }

  // Hover: peek at once, leave with a short grace so a wobble does not close it.
  let timer = 0
  function hover(v: boolean) {
    inside = v
    clearTimeout(timer)
    if (v) {
      if (mode === 'rest') void go('peek')
      if (store.settings?.notchOpenOnHover) timer = window.setTimeout(() => void go('open'), 320)
    } else timer = window.setTimeout(() => { if (!inside) void go('rest') }, mode === 'open' ? 650 : 140)
  }
  onMount(() => {
    on('notch:hover', hover)
    on('notch:toggle', () => void go(mode === 'open' ? 'rest' : 'open'))
    on('notch:dismiss', () => void go('rest'))
    void store.start().catch(() => {})
    void api.notchGeometry().then((g) => { geo = g; sp.jump(boxes.rest); void api.notchState('rest', ...windows.rest) }).catch(() => {})
    const demo = !inTauri && new URLSearchParams(location.search).get('state')
    if (demo) setTimeout(() => void go(demo as NotchState), 300)
  })

  let sel = $state<Metric>('cpu')
  let projects = $state.raw<Project[]>([])
  const loadProjects = () => api.projects().then((p) => (projects = p), () => {})
  const servers = $derived(projects.flatMap((p) => p.servers.map((x) => ({ ...x, project: p.name }))))
  const top = $derived((s?.apps ?? []).filter((a) => a.kind !== 'system').sort((a, b) => valueOf(sel, b) - valueOf(sel, a)).slice(0, 4))
  const peak = $derived(Math.max(1e-9, ...top.map((a) => valueOf(sel, a))))
  const v = $derived(s ? verdict(s) : null)
  const def = $derived(METRICS[sel])
  function leave(page: Page) { void api.openMain(page).catch(() => {}); void go('rest') }
</script>

<svelte:window bind:innerWidth={W} onkeydown={(e) => e.key === 'Escape' && void go('rest')} oncontextmenu={(e) => e.preventDefault()} />

<svg class="shape" class:lift={mode === 'open'} aria-hidden="true"><path bind:this={shape} /></svg>
<div class="clip" bind:this={clip}>
  {#if s}
    <!-- Ears: what hovering shows. -->
    <button class="ears num" class:on={mode === 'peek'} tabindex={mode === 'peek' ? 0 : -1} aria-label="Open Insideout, CPU {f.pct(s.cpu.usage)}"
      style:width="{geo.width + EAR * 2}px" style:height="{bar}px" onclick={() => void go('open')}>
      <span class="ear"><Icon name="logo" size={17} /></span>
      <span class="ear r">
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="6" /><circle class="v" cx="8" cy="8" r="6" pathLength="100" stroke-dasharray="{Math.max(1, s.cpu.usage)} 100" /></svg>
        {f.pct(s.cpu.usage)}
      </span>
    </button>

    <div class="open" class:on={mode === 'open'} inert={mode !== 'open'} style:width="{OPEN_W}px" style:height="{OPEN_H}px">
      <div class="bar" style:height="{bar}px" style:--gap="{geo.hasNotch ? geo.width + 16 : 16}px">
        <span class="state {v?.level}"><Icon name={v?.level === 'good' ? 'logo' : 'warn'} size={15} /><span class="clip-t">{v?.level === 'good' ? 'Running well' : v?.title}</span></span>
        <span class="tools">
          {#if s.energy.battery}<span class="num bat"><i><b style:width="{s.energy.battery.percent}%"></b></i>{f.pct(s.energy.battery.percent)}</span>{/if}
          <button class="iconbtn" aria-label="Settings" onclick={() => leave('settings')}><Icon name="settings" size={15} /></button>
          <button class="iconbtn" aria-label="Open the main window" onclick={() => leave('overview')}><Icon name="window" size={15} /></button>
        </span>
      </div>

      <div class="body">
        <div class="list" role="tablist" aria-label="Readings" aria-orientation="vertical">
          {#each READINGS as m (m)}
            {@const [n, u] = headline(m, s, store.settings)}
            <button role="tab" aria-selected={sel === m} onclick={() => (sel = m)} ondblclick={() => leave(m as Page)}>
              <span style:color="var(--{m})"><Icon name={m} size={15} /></span>{METRICS[m].title}<span class="num val">{n}<small>{u}</small></span>
            </button>
          {/each}
        </div>
        <div class="main" role="tabpanel" aria-label={def.title}>
          <div class="big num">
            {#key sel}<strong>{headline(sel, s, store.settings)[0]}<small>{headline(sel, s, store.settings)[1]}</small></strong>{/key}
            {#if mode === 'open'}<div class="spark"><Spark points={livePoints(sel, store.recent)} color="--{sel}" stacked={def.stacked} max={['cpu', 'gpu', 'memory'].includes(sel) ? def.max?.(s) : undefined} count={120} /></div>{/if}
          </div>
          <div class="apps">
            {#each top as a (a.id)}
              <button onclick={() => leave(sel as Page)}>
                <AppIcon path={a.path} name={a.name} size={18} /><span class="clip-t">{a.name}</span>
                <span class="meter"><i style:width="{(valueOf(sel, a) / peak) * 100}%" style:background="var(--{sel})"></i></span>
                <span class="num">{def.unit(valueOf(sel, a))}</span>
              </button>
            {/each}
          </div>
        </div>
      </div>

      <button class="foot num" onclick={() => leave(servers.length ? 'projects' : 'sensors')}>
        {#if servers.length}
          <Icon name="projects" size={14} />
          {#each servers.slice(0, 3) as x (x.pid)}<span class:idle={x.idle}>{x.project}<b>{x.ports[0] ? ':' + x.ports[0] : ''}</b></span>{/each}
          {#if servers.length > 3}<span>{servers.length - 3} more</span>{/if}
        {:else}<span>Up {f.duration(s.uptimeSec)}</span>{/if}
        {#if s.thermal.cpu !== null}<span class="end"><Icon name="temperature" size={14} />{f.temp(s.thermal.cpu, store.settings?.temperatureUnit)}</span>{/if}
      </button>
    </div>
  {/if}
</div>

<style>
  .shape { position: fixed; inset: 0; width: 100%; height: 100%; overflow: visible; pointer-events: none; filter: drop-shadow(0 0 0 transparent); transition: filter 0.3s; }
  .shape.lift { filter: drop-shadow(0 6px 10px rgb(0 0 0 / 0.45)); }
  .shape path { fill: #000; }
  .clip { position: fixed; inset: 0; }
  .clip-t { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }

  .ears { position: absolute; top: 0; left: 50%; translate: -50% 0; display: flex; justify-content: space-between; align-items: center; opacity: 0; pointer-events: none; transition: opacity 0.1s; outline-offset: -4px; }
  .ears.on { opacity: 1; pointer-events: auto; transition: opacity 0.18s 0.07s; }
  .ear { display: flex; align-items: center; justify-content: center; gap: 5px; width: 72px; font-size: 12px; font-weight: 560; scale: 0.8; transition: scale 0.3s var(--ease); }
  .ears.on .ear { scale: 1; }
  .ear svg { rotate: -90deg; fill: none; stroke-width: 2.4; stroke: rgb(255 255 255 / 0.18); }
  .ear .v { stroke: var(--cpu); stroke-linecap: round; }

  .open { position: absolute; top: 0; left: 50%; translate: -50% 0; display: flex; flex-direction: column; opacity: 0; scale: 0.94; transform-origin: 50% 0; filter: blur(6px); transition: opacity 0.12s, scale 0.2s, filter 0.12s; pointer-events: none; }
  .open.on { opacity: 1; scale: 1; filter: none; pointer-events: auto; transition: opacity 0.22s 0.08s, scale 0.42s var(--ease), filter 0.26s 0.06s; }

  .bar { display: grid; grid-template-columns: 1fr 1fr; column-gap: var(--gap); align-items: center; padding: 0 14px 0 20px; flex: none; }
  .state { display: flex; align-items: center; gap: 8px; font-size: 12.5px; font-weight: 540; min-width: 0; }
  .state.warn { color: var(--warn); } .state.crit { color: var(--crit); }
  .tools { display: flex; align-items: center; justify-content: flex-end; gap: 2px; }
  .tools .iconbtn:hover { background: rgb(255 255 255 / 0.12); }
  .bat { display: flex; align-items: center; gap: 6px; margin-right: 6px; font-size: 12px; color: var(--ink-2); }
  .bat i { width: 20px; height: 10px; padding: 1.5px; border-radius: 3.5px; box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.35); }
  .bat b { display: block; height: 100%; border-radius: 1.5px; background: var(--ink); }

  .body { flex: 1; display: grid; grid-template-columns: 198px 1fr; gap: 20px; padding: 12px 20px 0 12px; min-height: 0; }
  .list { display: flex; flex-direction: column; gap: 2px; }
  .list button { display: flex; align-items: center; gap: 9px; height: 36px; padding: 0 10px; border-radius: 10px; font-weight: 500; color: var(--ink-2); transition: background 0.12s, color 0.12s; }
  .list button:hover { background: rgb(255 255 255 / 0.06); }
  .list button[aria-selected='true'] { background: rgb(255 255 255 / 0.11); color: var(--ink); }
  .val { margin-left: auto; font-weight: 560; color: var(--ink); }
  small { font-size: 11px; font-weight: 480; color: var(--ink-3); margin-left: 2px; }
  .main { display: flex; flex-direction: column; min-width: 0; }
  .big { display: flex; align-items: flex-end; gap: 18px; height: 76px; }
  .big strong { font-size: 38px; line-height: 1; font-weight: 540; letter-spacing: -0.035em; white-space: nowrap; min-width: 112px; padding-bottom: 6px; animation: rise 0.28s var(--ease); }
  .big small { font-size: 16px; margin-left: 4px; letter-spacing: 0; }
  @keyframes rise { from { opacity: 0; transform: translateY(6px); } }
  .spark { flex: 1; min-width: 0; height: 72px; }
  .apps { margin: 10px -8px 0; }
  .apps button { display: grid; grid-template-columns: 18px minmax(0, 1fr) 84px 76px; gap: 10px; align-items: center; width: 100%; height: 33px; padding: 0 8px; border-radius: 8px; font-weight: 500; }
  .apps button:hover { background: rgb(255 255 255 / 0.07); }
  .apps .num { text-align: right; font-weight: 540; }
  .meter { height: 4px; border-radius: 2px; background: rgb(255 255 255 / 0.12); overflow: hidden; }
  .meter i { display: block; height: 100%; border-radius: 2px; }

  .foot { display: flex; align-items: center; gap: 14px; height: 44px; margin: 0 22px; font-size: 12px; color: var(--ink-3); border-top: 1px solid rgb(255 255 255 / 0.1); flex: none; }
  .foot > span { white-space: nowrap; color: var(--ink-2); }
  .foot b { font-weight: 480; color: var(--ink-3); }
  .foot .idle { color: var(--ink-4); }
  .foot:hover { color: var(--ink); }
  .foot .end { margin-left: auto; display: flex; align-items: center; gap: 4px; }
</style>
