<script lang="ts">
  import type { HistoryPoint } from './types'
  import { alpha, area, niceMax, prep, token, trace } from './draw'
  let { points, color, max, stacked = false, count = 90, theme = '' }: {
    points: HistoryPoint[]; color: string; max?: number; stacked?: boolean; count?: number; theme?: string
  } = $props()
  let el: HTMLCanvasElement
  let width = $state(0)
  $effect(() => {
    void width; void theme
    const r = prep(el)
    if (!r) return
    const [g, w, h] = r
    const p = points.slice(-count)
    if (p.length < 2) return
    const val = (q: HistoryPoint) => q.v + (stacked ? (q.v2 ?? 0) : 0)
    const top = max ?? niceMax(Math.max(...p.map(val)) * 1.05)
    const hue = token(el, color)
    const xy = p.map((q, i) => ({ x: w - 3 - (p.length - 1 - i) * ((w - 3) / (count - 1)), y: h - 1 - (Math.min(val(q), top) / top) * (h - 5) }))
    const f = g.createLinearGradient(0, 0, 0, h)
    f.addColorStop(0, alpha(hue, 0.26)); f.addColorStop(1, alpha(hue, 0))
    area(g, xy, h, f)
    trace(g, xy)
    g.strokeStyle = hue; g.lineWidth = 1.5; g.lineJoin = 'round'; g.stroke()
    const e = xy[xy.length - 1]
    g.beginPath(); g.arc(e.x, e.y, 2.25, 0, 7); g.fillStyle = hue; g.fill()
  })
</script>
<canvas bind:this={el} bind:clientWidth={width} aria-hidden="true"></canvas>
<style>canvas { display: block; width: 100%; height: 100%; }</style>
