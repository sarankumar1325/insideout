<script lang="ts">
  import { slide } from 'svelte/transition'
  import { cubicOut } from 'svelte/easing'
  import type { AppGroup, HistoryApp, Metric, ProcessInfo } from './types'
  import { api } from './api'
  import { store, valueOf } from './store.svelte'
  import { METRICS } from './metrics'
  import { appMenu, processMenu } from './ui.svelte'
  import * as f from './format'
  import AppIcon from './AppIcon.svelte'
  import Icon from './Icon.svelte'

  /** `past` swaps live totals for averages over a period. */
  let { metric, past = null, caption }: { metric: Metric; past?: HistoryApp[] | null; caption: string } = $props()

  const COLS: Record<Metric, [string, (a: AppGroup) => string][]> = {
    cpu: [['CPU time', (a) => f.duration(a.cpuTimeSec)], ['Threads', (a) => a.threads.toLocaleString()]],
    memory: [['Share', (a) => f.share((a.memory / store.snap!.memory.total) * 100)], ['Processes', (a) => a.processCount.toLocaleString()]],
    disk: [['Read', (a) => f.rate(a.diskRead)], ['Write', (a) => f.rate(a.diskWrite)]],
    network: [['Down', (a) => f.rate(a.netDown)], ['Up', (a) => f.rate(a.netUp)]],
    gpu: [['CPU', (a) => f.share(a.cpu)], ['Memory', (a) => f.mem(a.memory)]],
    energy: [['CPU', (a) => f.share(a.cpu)], ['GPU', (a) => f.share(a.gpu)]],
    temperature: [['CPU time', (a) => f.duration(a.cpuTimeSec)], ['Threads', (a) => a.threads.toLocaleString()]],
  }
  const cols = $derived(COLS[metric])
  const unit = $derived(METRICS[metric].unit)
  const showSystem = $derived(store.settings?.showSystemProcesses ?? false)
  const system = $derived(store.snap?.apps.find((a) => a.kind === 'system'))

  // Rows hold their place while the pointer is over the list, so nothing moves under a click.
  let held = $state.raw<string[] | null>(null)
  const rows = $derived.by(() => {
    const all = (store.snap?.apps ?? []).filter((a) => showSystem || a.kind !== 'system')
    const sorted = [...all].sort((a, b) => valueOf(metric, b) - valueOf(metric, a))
    if (!held) return sorted
    const pos = new Map(held.map((id, i) => [id, i]))
    return sorted.sort((a, b) => (pos.get(a.id) ?? 1e6) - (pos.get(b.id) ?? 1e6))
  })
  const top = $derived(Math.max(1e-9, ...(past ? past.map((p) => p.value) : rows.map((a) => valueOf(metric, a)))))

  let open = $state<string | null>(null)
  let procs = $state.raw<ProcessInfo[] | null>(null)
  let full = $state(false)
  const procVal = (p: ProcessInfo) => ({ cpu: p.cpu, temperature: p.cpu, memory: p.memory, disk: p.diskRead + p.diskWrite, network: p.memory, gpu: p.gpu, energy: p.watts })[metric]
  const procUnit = $derived(metric === 'network' ? f.mem : unit)
  function toggle(id: string) { open = open === id ? null : id; procs = null; full = false }
  $effect(() => {
    void store.snap
    const id = open
    if (!id || past) return
    api.processes(id).then((p) => { if (id === open) procs = p }, () => {})
  })
  $effect(() => {
    const id = store.focusApp
    if (!id || !store.snap) return
    store.focusApp = null
    open = id; procs = null; full = false
    requestAnimationFrame(() => document.getElementById('app-' + id)?.scrollIntoView({ block: 'center' }))
  })
  const list = $derived(procs ? [...procs].sort((a, b) => procVal(b) - procVal(a)) : [])
</script>

<section aria-label={caption}>
  <div class="grid head" class:past={!!past}>
    <span class="cap">{caption}</span>
    <span></span>
    <span class="r">{metric === 'memory' ? 'Memory' : metric === 'temperature' ? 'CPU' : METRICS[metric].title}</span>
    {#if !past}{#each cols as [label]}<span class="r">{label}</span>{/each}<span></span>{/if}
  </div>

  {#if past}
    {#each past as a (a.id)}
      <div class="grid row past">
        <span class="who"><AppIcon path={a.path} name={a.name} /><span class="clip">{a.name}</span></span>
        <span class="bar"><i style:width="{(a.value / top) * 100}%" style:background="var(--{metric})"></i></span>
        <span class="r num strong">{(metric === 'temperature' ? f.share : unit)(a.value)}</span>
      </div>
    {:else}<p class="none">No app stood out in this period.</p>{/each}
  {:else}
    <div role="list" onpointerenter={() => (held = rows.map((a) => a.id))} onpointerleave={() => (held = null)}>
      {#each rows as a (a.id)}
        {@const v = valueOf(metric, a)}
        <div role="listitem" id="app-{a.id}">
          <div class="grid row" class:open={open === a.id} class:quiet={a.paused}>
            <button class="hit" aria-expanded={open === a.id} aria-label="{a.name}, {unit(v)}" onclick={() => toggle(a.id)} oncontextmenu={(e) => appMenu(e, a)}></button>
            <span class="who">
              <AppIcon path={a.path} name={a.name} /><span class="clip">{a.name}</span>
              {#if a.paused}<span class="tag">Paused</span>{:else if a.processCount > 1}<span class="count num">{a.processCount}</span>{/if}
              <span class="chev"><Icon name="chevron" size={12} /></span>
            </span>
            <span class="bar"><i style:width="{(v / top) * 100}%" style:background="var(--{metric === 'temperature' ? 'cpu' : metric})"></i></span>
            <span class="r num strong">{unit(v)}</span>
            {#each cols as [, get]}<span class="r num dim">{get(a)}</span>{/each}
            <button class="iconbtn more" aria-label="Actions for {a.name}" onclick={(e) => appMenu(e, a)}><Icon name="more" /></button>
          </div>
          {#if open === a.id && procs}
            <div class="procs" transition:slide={{ duration: 180, easing: cubicOut }}>
              {#each full ? list : list.slice(0, 8) as p (p.pid)}
                <!-- svelte-ignore a11y_no_static_element_interactions -->
                <div class="proc" oncontextmenu={(e) => processMenu(e, p)}>
                  <span class="clip" title={p.path ?? p.name}>{p.name}</span>
                  <span class="num pid">{p.pid}</span>
                  <span class="r num">{p.limited ? 'Private to macOS' : procUnit(procVal(p))}</span>
                  <button class="iconbtn more" aria-label="Actions for process {p.pid}" onclick={(e) => processMenu(e, p)}><Icon name="more" /></button>
                </div>
              {/each}
              {#if list.length > 8 && !full}<button class="all" onclick={() => (full = true)}>Show all {list.length}</button>{/if}
            </div>
          {/if}
        </div>
      {/each}
    </div>
    {#if system}
      <button class="sys" onclick={() => store.save({ showSystemProcesses: !showSystem })}>
        {showSystem ? 'Hide macOS processes' : `${f.plural(system.processCount, 'macOS process', 'macOS processes')} hidden, holding ${f.mem(system.memory)}. Show`}
      </button>
    {/if}
  {/if}
</section>

<style>
  .grid { display: grid; grid-template-columns: minmax(180px, 1fr) minmax(60px, 160px) 92px 84px 84px 26px; column-gap: 12px; align-items: center; padding: 0 10px 0 12px; }
  .grid.past { grid-template-columns: minmax(180px, 1fr) minmax(60px, 260px) 92px; }
  .head { height: 32px; font-size: 12px; color: var(--ink-3); border-bottom: 1px solid var(--line); margin-bottom: 4px; }
  .cap { color: var(--ink); font-weight: 540; font-size: 13px; }
  .r { text-align: right; white-space: nowrap; }
  .row { position: relative; height: 36px; border-radius: 7px; }
  .row:hover, .row.open { background: var(--hover); }
  .hit { position: absolute; inset: 0; border-radius: 7px; }
  .who { display: flex; align-items: center; gap: 9px; min-width: 0; pointer-events: none; font-weight: 500; }
  .quiet .who { opacity: 0.55; }
  .count { font-size: 11.5px; color: var(--ink-4); font-weight: 450; }
  .tag { font-size: 11px; color: var(--ink-3); padding: 1px 6px; border-radius: 5px; background: var(--active); }
  .chev { color: var(--ink-4); opacity: 0; transition: rotate 0.18s var(--ease), opacity 0.12s; }
  .row:hover .chev, .row.open .chev, .hit:focus-visible ~ .who .chev { opacity: 1; }
  .row.open .chev { rotate: 90deg; }
  .bar { height: 4px; border-radius: 2px; background: var(--track); overflow: hidden; pointer-events: none; }
  .bar i { display: block; height: 100%; border-radius: 2px; min-width: 1px; }
  .strong { font-weight: 540; }
  .more { position: relative; opacity: 0; }
  .row:hover .more, .proc:hover .more, .more:focus-visible { opacity: 1; }
  .procs { margin: 2px 0 8px 21px; padding-left: 20px; border-left: 1px solid var(--line); }
  .proc { display: grid; grid-template-columns: minmax(0, 1fr) 60px 120px 26px; column-gap: 12px; align-items: center; height: 27px; padding: 0 10px 0 0; font-size: 12.5px; color: var(--ink-2); border-radius: 6px; }
  .pid { color: var(--ink-4); text-align: right; }
  .all, .sys { font-size: 12.5px; color: var(--ink-3); }
  .all { height: 27px; }
  .all:hover, .sys:hover { color: var(--ink); }
  .sys { display: block; padding: 10px 12px; }
  .none { padding: 20px 12px; color: var(--ink-3); }
</style>
