<script lang="ts">
  import type { History, HistoryApp, Metric, Range } from '../lib/types'
  import { api } from '../lib/api'
  import { livePoints, store } from '../lib/store.svelte'
  import { headline, METRICS } from '../lib/metrics'
  import * as f from '../lib/format'
  import Header from '../lib/Header.svelte'
  import Segmented from '../lib/Segmented.svelte'
  import Chart from '../lib/Chart.svelte'
  import AppTable from '../lib/AppTable.svelte'
  import Cores from '../lib/Cores.svelte'

  let { metric }: { metric: Metric } = $props()
  const def = $derived(METRICS[metric])
  const s = $derived(store.snap!)
  let range = $state<Range>('live')
  let hist = $state.raw<History | null>(null)
  let past = $state.raw<HistoryApp[] | null>(null)
  let cursor = $state<number | null>(null)
  const theme = $derived(store.settings?.theme ?? '')

  // Refresh stored ranges once a minute. Live comes from memory.
  $effect(() => {
    const m = metric, r = range
    hist = null; past = null; cursor = null
    if (r === 'live') return
    let on = true
    const load = async () => {
      const h = await api.history(m, r)
      if (on) hist = h
    }
    const fail = (e: unknown) => store.fail(e)
    load().catch(fail)
    const id = setInterval(() => load().catch(fail), 60_000)
    return () => { on = false; clearInterval(id) }
  })
  const live = $derived(livePoints(metric, store.recent))
  const from = $derived(range === 'live' ? s.ts - 6e5 : (hist?.from ?? 0))
  const to = $derived(range === 'live' ? s.ts : (hist?.to ?? 1))

  // Whoever was busy around the pointer, or over the whole period when it is elsewhere.
  $effect(() => {
    const h = hist, m = metric
    if (!h) return
    const c = cursor
    const half = Math.max(h.bucketMs * 1.5, 6e4)
    const [a, b] = c === null ? [h.from, h.to] : [c - half, c + half]
    let on = true
    const id = setTimeout(() => api.historyApps(m, a, b).then((x) => { if (on) past = x }, () => {}), c === null ? 0 : 50)
    return () => { on = false; clearTimeout(id) }
  })
  const most = $derived(metric === 'memory' ? 'Most memory' : metric === 'energy' ? 'Most power' : 'Busiest')
  const caption = $derived(range === 'live' ? 'Apps' : cursor === null
    ? `${most} over ${{ '12h': '12 hours', '24h': '24 hours', '7d': '7 days', '30d': '30 days' }[range]}`
    : `${most} around ${f.clock(cursor)}${to - from > 9e7 ? `, ${f.dayOf(cursor)}` : ''}`)

  const facts = $derived.by((): [string, string][] => {
    switch (metric) {
      case 'cpu': return [['User', f.share(s.cpu.user)], ['System', f.share(s.cpu.system)], ['Load', s.cpu.load.map((x) => x.toFixed(2)).join('  ')], ['Processes', s.cpu.processCount.toLocaleString()], ['Threads', s.cpu.threadCount.toLocaleString()]]
      case 'memory': return [['Apps', f.mem(s.memory.app)], ['Wired', f.mem(s.memory.wired)], ['Compressed', f.mem(s.memory.compressed)], ['Cached', f.mem(s.memory.cached)], ['Swap', f.mem(s.memory.swapUsed)], ['Pressure', { normal: 'Normal', warning: 'High', critical: 'Critical' }[s.memory.pressure]]]
      case 'disk': return [['Read', f.rate(s.disk.readBps)], ['Write', f.rate(s.disk.writeBps)], ['Free', f.size(s.disk.free)], ['Capacity', f.size(s.disk.total)]]
      case 'network': return [['Down', f.rate(s.network.downBps)], ['Up', f.rate(s.network.upBps)], ['Down today', f.size(s.network.todayDown)], ['Up today', f.size(s.network.todayUp)], ['Interface', s.network.iface ?? 'Offline']]
      case 'gpu': return [['Chip', store.info?.chip ?? ''], ['Cores', String(store.info?.gpuCores ?? '–')], ['Memory', f.mem(s.gpu.memory)]]
      case 'energy': {
        const b = s.energy.battery
        if (!b) return [['Source', 'Power adapter']]
        const out: [string, string][] = [['Battery', f.pct(b.percent)], ['Source', b.charging ? 'Charging' : b.onAc ? 'Power adapter' : 'Battery']]
        if (b.minutesLeft) out.push([b.charging ? 'Full in' : 'Time left', f.duration(b.minutesLeft * 60)])
        if (b.healthPct !== null) out.push(['Capacity', f.pct(b.healthPct)])
        if (b.cycles !== null) out.push(['Cycles', String(b.cycles)])
        return out
      }
      default: return []
    }
  })
  const head = $derived(headline(metric, s, store.settings))
  const sub = $derived({ cpu: `${store.info?.chip ?? ''}`, memory: `in use of ${f.ram(s.memory.total)}`, disk: 'read and write', network: 'down', gpu: 'busy', energy: s.energy.systemWatts === null ? 'battery' : 'for the whole Mac', temperature: '' }[metric])
</script>

<Header title={def.title}>
  <Segmented label="Period" bind:value={range} options={[['live', 'Live'], ['12h', '12h'], ['24h', '24h'], ['7d', '7d'], ['30d', '30d']]} />
</Header>
<div class="page">
  <div class="top">
    <div class="now num"><strong>{head[0]}</strong><span class="u">{head[1]}</span><span class="sub">{sub}</span></div>
    <dl>{#each facts as [k, v]}<div><dt>{k}</dt><dd class="num">{v}</dd></div>{/each}</dl>
  </div>
  {#if metric === 'cpu'}<Cores cores={s.cpu.cores} perf={store.info?.coresPerf ?? 0} />{/if}
  <div class="chart">
    <Chart points={range === 'live' ? live : (hist?.points ?? [])} {from} {to} gap={range === 'live' ? 25_000 : (hist?.bucketMs ?? 1) * 3}
      color="--{metric}" series={def.series} unit={def.unit} stacked={def.stacked} max={def.max?.(s)} {theme} bind:cursor />
  </div>
  <AppTable {metric} past={range === 'live' ? null : (past ?? [])} {caption} />
</div>

<style>
  .page { flex: 1; overflow-y: auto; padding: 22px 20px 28px; }
  .top { display: flex; flex-wrap: wrap; align-items: flex-end; justify-content: space-between; gap: 16px 32px; margin-bottom: 20px; }
  .now { display: flex; align-items: baseline; gap: 5px; }
  .now strong { font-size: 40px; line-height: 1; font-weight: 540; letter-spacing: -0.035em; }
  .u { font-size: 18px; color: var(--ink-3); font-weight: 500; }
  .sub { color: var(--ink-3); margin-left: 6px; }
  dl { display: flex; flex-wrap: wrap; gap: 8px 24px; margin: 0; }
  dt { font-size: 12px; color: var(--ink-3); }
  dd { margin: 1px 0 0; font-weight: 520; white-space: pre; }
  .chart { margin-bottom: 20px; }
</style>
