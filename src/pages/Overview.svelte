<script lang="ts">
  import { store, livePoints } from '../lib/store.svelte'
  import { headline, METRICS, READINGS, verdict } from '../lib/metrics'
  import { askQuit } from '../lib/ui.svelte'
  import { api } from '../lib/api'
  import type { Metric } from '../lib/types'
  import * as f from '../lib/format'
  import Header from '../lib/Header.svelte'
  import Spark from '../lib/Spark.svelte'
  import AppIcon from '../lib/AppIcon.svelte'
  import Icon from '../lib/Icon.svelte'

  const s = $derived(store.snap!)
  const v = $derived(verdict(s))
  const culprit = $derived(s.apps.find((a) => a.id === v.appId))
  let hot = $state<string | null>(null)

  // Memory as one bar. Each app that is wide enough to hold its icon gets a block; the rest are pooled.
  const parts = $derived.by(() => {
    const total = s.memory.total
    const apps = s.apps.filter((a) => a.kind !== 'system')
    const big = apps.filter((a) => a.memory / total > 0.026).slice(0, 9)
    const named = big.reduce((n, a) => n + a.memory, 0)
    // Shared pages make the sum of apps differ from the kernel's own figure, so macOS is what is left.
    const small = Math.min(apps.reduce((n, a) => n + a.memory, 0) - named, Math.max(0, s.memory.used - named))
    return { big, small, rest: Math.max(0, s.memory.used - named - small), free: Math.max(0, total - Math.max(named, s.memory.used)) }
  })
  const used = $derived(f.memParts(s.memory.used))
  const detail = $derived.by((): Record<string, string> => ({
    cpu: `${f.share(s.cpu.user)} user, ${f.share(s.cpu.system)} system`,
    memory: `of ${f.ram(s.memory.total)}, ${{ normal: 'pressure normal', warning: 'pressure high', critical: 'pressure critical' }[s.memory.pressure]}`,
    gpu: `${f.mem(s.gpu.memory)} of memory`,
    network: `${f.rate(s.network.upBps)} up, ${f.size(s.network.todayDown)} today`,
    disk: `${f.size(s.disk.free)} free of ${f.size(s.disk.total)}`,
    energy: s.energy.battery ? `Battery ${f.pct(s.energy.battery.percent)}${s.energy.battery.charging ? ', charging' : s.energy.battery.minutesLeft && !s.energy.battery.onAc ? `, ${f.duration(s.energy.battery.minutesLeft * 60)} left` : ''}` : 'On power adapter',
  }))
  function open(id: string | null, page: Metric) { store.focusApp = id; store.page = page as typeof store.page }
  $effect(() => { api.alerts().then((a) => (store.alerts = a), () => {}) })
</script>

<Header title="Overview" />
<div class="page">
  <div class="verdict">
    <div>
      <h2>{#if v.level !== 'good'}<span class={v.level}><Icon name="warn" size={20} /></span>{/if}{v.title}</h2>
      <p>{v.detail}</p>
    </div>
    {#if culprit && v.level !== 'good'}
      <div class="acts">
        <button class="btn" onclick={() => open(culprit.id, v.page)}>Show details</button>
        {#if culprit.canQuit}<button class="btn solid" onclick={() => askQuit(culprit)}>Quit {culprit.name}…</button>{/if}
      </div>
    {/if}
  </div>

  <div class="load">
    <div class="line num">
      <span><b>{used.join(' ')}</b> <span class="dim">in use of {f.ram(s.memory.total)}</span></span>
      <span class="dim">{f.plural(s.cpu.processCount, 'process', 'processes')} in {f.plural(s.apps.length, 'group')}</span>
    </div>
    <div class="strip" class:hot={hot !== null}>
      {#each parts.big as a (a.id)}
        <button class="app" class:on={hot === a.id} style:flex-grow={a.memory} aria-label="{a.name}, {f.mem(a.memory)}"
          onpointerenter={() => (hot = a.id)} onpointerleave={() => (hot = null)} onfocus={() => (hot = a.id)} onblur={() => (hot = null)} onclick={() => open(a.id, 'memory')}>
          <AppIcon path={a.path} name={a.name} size={22} />
        </button>
      {/each}
      {#if parts.small > 0}<span class="pool" style:flex-grow={parts.small} title="Smaller apps, {f.mem(parts.small)}"></span>{/if}
      {#if parts.rest > 0}<span class="sys" style:flex-grow={parts.rest} title="macOS, {f.mem(parts.rest)}"></span>{/if}
      <span class="free" style:flex-grow={parts.free} title="Available, {f.mem(parts.free)}"></span>
    </div>
    <ol>
      {#each parts.big.slice(0, 5) as a (a.id)}
        <li class:on={hot === a.id}>
          <button onpointerenter={() => (hot = a.id)} onpointerleave={() => (hot = null)} onclick={() => open(a.id, 'memory')}>
            <span class="clip">{a.name}</span><span class="num">{f.mem(a.memory)}</span>
          </button>
        </li>
      {/each}
    </ol>
  </div>

  <div class="cells">
    {#each READINGS as m (m)}
      {@const [n, u] = headline(m, s, store.settings)}
      <button class="cell" onclick={() => open(null, m)}>
        <span class="t"><span style:color="var(--{m})"><Icon name={m} /></span>{METRICS[m].title}</span>
        <span class="n num">{n}<small>{u}</small></span>
        <span class="d num clip">{detail[m]}</span>
        <span class="s"><Spark points={livePoints(m, store.recent)} color="--{m}" stacked={METRICS[m].stacked} max={m === 'network' || m === 'disk' || m === 'energy' ? undefined : METRICS[m].max?.(s)} theme={store.settings?.theme} /></span>
      </button>
    {/each}
  </div>

  <div class="alerts">
    <h3>Recent alerts</h3>
    {#each store.alerts.slice(0, 5) as a (a.id)}
      <button class="alert" onclick={() => open(a.appId, ({ cpu: 'cpu', memoryGrowth: 'memory', diskWrite: 'disk', network: 'network', pressure: 'memory' } as const)[a.rule])}>
        <AppIcon path={a.appPath} name={a.appName ?? ''} size={18} /><span class="clip">{a.message}</span><time class="dim">{f.when(a.ts)}</time>
      </button>
    {:else}<p class="dim">Nothing yet. When an app misbehaves, it is named here and in a notification.</p>{/each}
  </div>
</div>

<style>
  .page { flex: 1; overflow-y: auto; padding: 26px 20px 28px; display: flex; flex-direction: column; gap: 28px; }
  .verdict { display: flex; align-items: center; justify-content: space-between; gap: 24px; }
  h2 { display: flex; align-items: center; gap: 9px; font-size: 24px; line-height: 1.2; letter-spacing: -0.024em; font-weight: 540; }
  .verdict p { margin-top: 5px; color: var(--ink-3); font-size: 14px; }
  .warn { color: var(--warn); } .crit { color: var(--crit); }
  .acts { display: flex; gap: 8px; flex: none; }

  .line { display: flex; justify-content: space-between; margin-bottom: 9px; }
  .line b { font-weight: 560; }
  .strip { display: flex; gap: 2px; height: 46px; border-radius: 10px; overflow: hidden; }
  .strip > * { flex: 1 1 0; min-width: 0; transition: background 0.14s, opacity 0.14s; }
  .app { display: grid; place-items: center; background: color-mix(in oklab, var(--memory) 34%, var(--panel)); min-width: 28px !important; }
  .app:focus-visible { outline-offset: -2px; border-radius: 4px; }
  .strip.hot .app:not(.on) { opacity: 0.5; }
  .app.on { background: color-mix(in oklab, var(--memory) 62%, var(--panel)); }
  .pool { background: color-mix(in oklab, var(--memory) 20%, var(--panel)); }
  .sys { background: var(--active); }
  .free { background: repeating-linear-gradient(135deg, var(--line) 0 1px, transparent 1px 6px); }
  ol { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 2px; list-style: none; margin: 8px -8px 0; padding: 0; }
  li button { display: flex; flex-direction: column; width: 100%; padding: 5px 8px; border-radius: 7px; font-size: 12.5px; color: var(--ink-3); }
  li button .num { color: var(--ink); font-weight: 520; }
  li.on button { background: var(--hover); }

  .cells { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 1px; background: var(--line); border-radius: 12px; overflow: hidden; box-shadow: 0 0 0 1px var(--line); flex: none; }
  .cell { display: grid; grid-template-columns: 1fr auto; padding: 14px 14px 0; background: var(--panel); transition: background 0.12s; min-width: 0; }
  .cell:hover { background: color-mix(in oklab, var(--panel), var(--ink) 3%); }
  .cell:focus-visible { outline-offset: -3px; border-radius: 12px; }
  .t { display: flex; align-items: center; gap: 7px; font-weight: 520; color: var(--ink-2); }
  .n { font-size: 20px; line-height: 20px; font-weight: 540; letter-spacing: -0.02em; }
  .n small { font-size: 12px; color: var(--ink-3); font-weight: 480; margin-left: 2px; letter-spacing: 0; }
  .d { grid-column: 1 / -1; font-size: 12px; color: var(--ink-3); margin-top: 6px; }
  .s { grid-column: 1 / -1; height: 46px; margin: 8px -14px 0; }

  .alerts h3 { font-size: 13px; font-weight: 540; margin-bottom: 6px; }
  .alert { display: grid; grid-template-columns: 18px 1fr auto; gap: 10px; align-items: center; width: calc(100% + 16px); margin: 0 -8px; padding: 0 8px; height: 34px; border-radius: 7px; }
  .alert:hover { background: var(--hover); }
  time { font-size: 12px; }
</style>
