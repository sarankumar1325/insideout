<script lang="ts">
  import type { History, Range, Sensors } from '../lib/types'
  import { api } from '../lib/api'
  import { livePoints, store } from '../lib/store.svelte'
  import * as f from '../lib/format'
  import Header from '../lib/Header.svelte'
  import Segmented from '../lib/Segmented.svelte'
  import Chart from '../lib/Chart.svelte'
  import Icon from '../lib/Icon.svelte'
  let data = $state.raw<Sensors | null>(null)
  let range = $state<Range>('live')
  let hist = $state.raw<History | null>(null)
  const s = $derived(store.snap!)
  const unit = $derived(store.settings?.temperatureUnit ?? 'c')
  const t = (c: number) => f.temp(c, unit)
  $effect(() => { void store.snap; api.sensors().then((d) => (data = d), (e) => store.fail(e)) })
  $effect(() => {
    const r = range
    hist = null
    if (r !== 'live') api.history('temperature', r).then((h) => { if (r === range) hist = h }, (e) => store.fail(e))
  })
  const groups = $derived(['CPU', 'GPU', 'Memory', 'Battery', 'Storage', 'Other'].map((g) => ({ g, list: (data?.temps ?? []).filter((x) => x.group === g).sort((a, b) => b.celsius - a.celsius) })).filter((x) => x.list.length))
  const heat = $derived({ nominal: 'Running cool. macOS is not slowing anything down.', fair: 'Warm. macOS may start easing off background work.', serious: 'Hot. macOS is slowing your Mac to cool it.', critical: 'Very hot. macOS is slowing your Mac sharply.' }[s.thermal.state])
</script>
<Header title="Sensors"><Segmented label="Period" bind:value={range} options={[['live', 'Live'], ['12h', '12h'], ['24h', '24h'], ['7d', '7d'], ['30d', '30d']]} /></Header>
<div class="page">
  <div class="top">
    <div class="pair num">
      {#each [['CPU', s.thermal.cpu], ['GPU', s.thermal.gpu]] as const as [k, v]}<div><strong>{v === null ? '–' : t(v)}</strong><span class="dim">{k}</span></div>{/each}
    </div>
    <p class="dim">{heat}</p>
  </div>
  <Chart points={range === 'live' ? livePoints('temperature', store.recent) : (hist?.points ?? [])} from={range === 'live' ? s.ts - 6e5 : (hist?.from ?? 0)} to={range === 'live' ? s.ts : (hist?.to ?? 1)}
    gap={range === 'live' ? 25_000 : (hist?.bucketMs ?? 1) * 3} color="--temperature" series={['CPU', 'GPU']} unit={t} max={100} height={180} theme={store.settings?.theme} />
  <div class="cols">
    <section>
      <h2>Temperatures</h2>
      {#each groups as { g, list }}
        {#each list as x, i}
          <div class="row"><span class="g">{i ? '' : g}</span><span class="clip">{x.name}</span><span class="bar"><i style:width="{Math.min(100, x.celsius)}%"></i></span><span class="num r">{t(x.celsius)}</span></div>
        {/each}
      {:else}<p class="dim pad">{data ? 'No sensors could be read on this Mac.' : 'Reading sensors…'}</p>{/each}
    </section>
    <section>
      <h2>Fans</h2>
      {#each data?.fans ?? [] as x}<div class="acc"><span>{x.name}</span><span class="num r">{Math.round(x.rpm).toLocaleString()} rpm</span></div>
      {:else}<p class="dim pad">{store.info && !store.info.hasFans ? `${store.info.model} has no fan. It cools itself through its case.` : 'No fan readings.'}</p>{/each}
      <h2 class="next">Accessories</h2>
      {#each data?.accessories ?? [] as x}
        <div class="acc"><Icon name={x.kind} /><span class="clip">{x.name}{#if x.detail}<small>{x.detail}</small>{/if}</span><span class="num r" class:low={x.percent <= 20}>{x.percent <= 20 ? 'Low, ' : ''}{x.percent}%</span></div>
      {:else}<p class="dim pad">Headphones, mice and keyboards show up here when they are connected.</p>{/each}
    </section>
  </div>
</div>
<style>
  .page { flex: 1; overflow-y: auto; padding: 22px 20px 28px; }
  .top { display: flex; justify-content: space-between; align-items: flex-end; margin-bottom: 20px; gap: 24px; }
  .pair { display: flex; gap: 28px; }
  .pair div { display: flex; align-items: baseline; gap: 6px; }
  strong { font-size: 40px; line-height: 1; font-weight: 540; letter-spacing: -0.035em; }
  .cols { display: grid; grid-template-columns: 3fr 2fr; gap: 36px; margin-top: 24px; }
  h2 { font-size: 13px; padding-bottom: 8px; border-bottom: 1px solid var(--line); margin-bottom: 4px; }
  .next { margin-top: 24px; }
  .row { display: grid; grid-template-columns: 60px minmax(0, 1fr) 90px 40px; gap: 12px; align-items: center; height: 30px; }
  .g { color: var(--ink-3); }
  .r { text-align: right; font-weight: 520; }
  .bar { height: 4px; border-radius: 2px; background: var(--track); overflow: hidden; }
  .bar i { display: block; height: 100%; background: var(--temperature); border-radius: 2px; }
  .acc { display: flex; align-items: center; gap: 10px; min-height: 36px; }
  .acc .r { margin-left: auto; white-space: nowrap; }
  small { display: block; font-size: 12px; color: var(--ink-3); }
  .low { color: var(--crit); }
  .pad { padding: 8px 0; }
</style>
