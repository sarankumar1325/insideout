<script lang="ts">
  import type { HistoryPoint } from './types'
  import { alpha, area, niceMax, prep, segments, token, trace } from './draw'
  import { clock, dayOf } from './format'

  let { points, from, to, gap, color, series, unit, max, stacked = false, height = 200, theme = '', cursor = $bindable(null) }: {
    points: HistoryPoint[]; from: number; to: number; gap: number; color: string; series: [string, string | null]
    unit: (n: number) => string; max?: number; stacked?: boolean; height?: number; theme?: string; cursor?: number | null
  } = $props()

  let el: HTMLCanvasElement
  let width = $state(0)
  const TOP = 8, BOTTOM = 22
  const top = $derived(max ?? niceMax(Math.max(0, ...points.map((p) => (stacked ? p.v + (p.v2 ?? 0) : Math.max(p.v, p.v2 ?? 0)))) * 1.02))
  const near = $derived.by(() => {
    if (cursor === null || !points.length) return null
    let best = points[0]
    for (const p of points) if (Math.abs(p.t - cursor) < Math.abs(best.t - cursor)) best = p
    return Math.abs(best.t - cursor) <= Math.max(gap, (to - from) / 60) ? best : null
  })
  const xOf = (t: number) => ((t - from) / (to - from)) * width
  const yOf = (v: number) => TOP + (1 - Math.min(v, top) / top) * (height - TOP - BOTTOM)

  function ticks(): { x: number; label: string }[] {
    const span = to - from
    const H = 36e5
    const step = span <= 7e5 ? 12e4 : span <= 13 * H ? 2 * H : span <= 25 * H ? 4 * H : span <= 8 * 24 * H ? 24 * H : 5 * 24 * H
    const off = new Date(from).getTimezoneOffset() * 6e4
    const out = []
    for (let t = Math.ceil((from - off) / step) * step + off; t < to; t += step) {
      const x = xOf(t)
      if (x > 24 && x < width - 40) out.push({ x, label: step >= 24 * H ? dayOf(t) : clock(t) })
    }
    return out
  }

  $effect(() => {
    void theme
    if (!width) return
    const r = prep(el)
    if (!r) return
    const [g, w] = r
    const hue = token(el, color), ink = token(el, '--ink-4'), line = token(el, '--line'), tint = token(el, '--ink-2')
    const base = height - BOTTOM
    g.font = "450 11px 'Inter Variable', sans-serif"
    g.lineWidth = 1
    for (const k of [0, 0.5, 1]) {
      const y = Math.round(yOf(top * k)) + 0.5
      g.strokeStyle = line
      g.beginPath(); g.moveTo(0, y); g.lineTo(w, y); g.stroke()
    }
    g.fillStyle = ink
    g.textAlign = 'center'
    for (const t of ticks()) g.fillText(t.label, t.x, height - 5)

    for (const seg of segments(points, gap)) {
      const one = seg.map((p) => ({ x: xOf(p.t), y: yOf(stacked ? p.v + (p.v2 ?? 0) : p.v) }))
      const f = g.createLinearGradient(0, TOP, 0, base)
      f.addColorStop(0, alpha(hue, 0.24)); f.addColorStop(1, alpha(hue, 0.02))
      area(g, one, base, f)
      trace(g, one)
      g.lineJoin = 'round'; g.lineWidth = 1.5; g.strokeStyle = hue; g.stroke()
      if (series[1]) {
        trace(g, seg.map((p) => ({ x: xOf(p.t), y: yOf(p.v2 ?? 0) })))
        g.lineWidth = 1.25; g.strokeStyle = tint; g.stroke()
      }
    }
    g.fillStyle = ink
    g.textAlign = 'right'
    g.fillText(unit(top), w - 1, yOf(top) + 14)
    g.fillText(unit(top / 2), w - 1, yOf(top / 2) + 14)

    if (near) {
      const x = xOf(near.t)
      g.strokeStyle = token(el, '--line-strong'); g.lineWidth = 1
      g.beginPath(); g.moveTo(Math.round(x) + 0.5, TOP); g.lineTo(Math.round(x) + 0.5, base); g.stroke()
      const dot = (v: number, c: string) => {
        g.beginPath(); g.arc(x, yOf(v), 4, 0, 7); g.fillStyle = c; g.fill()
        g.lineWidth = 2; g.strokeStyle = token(el, '--panel'); g.stroke()
      }
      if (series[1] && near.v2 !== null) dot(near.v2, tint)
      dot(stacked ? near.v + (near.v2 ?? 0) : near.v, hue)
    }
  })
  function move(e: PointerEvent) { if (points.length) cursor = from + (e.offsetX / width) * (to - from) }
  function key(e: KeyboardEvent) {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return
    e.preventDefault()
    cursor = Math.min(to, Math.max(from, (cursor ?? to) + ((to - from) / 60) * (e.key === 'ArrowLeft' ? -1 : 1)))
  }
</script>

<div class="wrap">
  <div class="legend num">
    <span><i style:background="var({color})"></i>{series[0]}<b>{near ? unit(near.v) : ''}</b></span>
    {#if series[1]}<span><i style:background="var(--ink-2)"></i>{series[1]}<b>{near && near.v2 !== null ? unit(near.v2) : ''}</b></span>{/if}
    <span class="at">{near ? (to - from > 864e5 ? dayOf(near.t) + ', ' : '') + clock(near.t) : ''}</span>
  </div>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <canvas bind:this={el} bind:clientWidth={width} style:height="{height}px" role="img" tabindex="0"
    aria-label="Chart of {series[0]}{series[1] ? ` and ${series[1]}` : ''}. Use the arrow keys to read values."
    onpointermove={move} onpointerleave={() => (cursor = null)} onkeydown={key} onblur={() => (cursor = null)}></canvas>
  {#if !points.length}<p class="empty">No readings in this period yet. Insideout records while it is open.</p>{/if}
</div>

<style>
  .wrap { position: relative; }
  canvas { display: block; width: 100%; }
  .legend { display: flex; gap: 16px; height: 24px; font-size: 12px; color: var(--ink-3); }
  .legend span { display: flex; align-items: center; gap: 6px; height: 18px; }
  .legend i { width: 8px; height: 2px; border-radius: 1px; }
  .legend b { font-weight: 540; color: var(--ink); min-width: 56px; }
  .legend .at { margin-left: auto; color: var(--ink-2); }
  .empty { position: absolute; inset: 24px 0 22px; display: grid; place-items: center; color: var(--ink-3); pointer-events: none; }
</style>
