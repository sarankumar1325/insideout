import type { Snapshot, StaticInfo } from './types'
import { headline, METRICS, READINGS } from './metrics'
import { livePoints } from './store.svelte'
import { alpha, area, niceMax, trace } from './draw'
import * as f from './format'

const DARK = { bg: '#0b0c0d', cell: '#121316', ink: '#f3f4f5', dim: '#8a8f98', line: '#1f2024', cpu: '#338ced', memory: '#9887ef', disk: '#d28e05', network: '#00a888', gpu: '#e76624', energy: '#0aac23' }
const LIGHT = { bg: '#f1f1f3', cell: '#fcfcfd', ink: '#17181b', dim: '#646973', line: '#dedee2', cpu: '#257de0', memory: '#6a4ce2', disk: '#b87a00', network: '#008f73', gpu: '#dc5a18', energy: '#008a17' }

/** Readings as an image. No app names and no Mac name, so it is safe to post. */
export function drawCard(cv: HTMLCanvasElement, s: Snapshot, recent: Snapshot[], info: StaticInfo, light: boolean) {
  const c = light ? LIGHT : DARK, W = 1200, H = 675, P = 56
  cv.width = W * 2; cv.height = H * 2
  const g = cv.getContext('2d')!
  g.scale(2, 2)
  const font = (px: number, w = 500) => { g.font = `${w} ${px}px 'Inter Variable', sans-serif`; g.letterSpacing = `${-0.02 * px}px` }
  g.fillStyle = c.bg; g.fillRect(0, 0, W, H)
  // mark
  g.strokeStyle = c.ink; g.lineWidth = 3.4; g.lineCap = 'round'; g.lineJoin = 'round'
  g.save(); g.translate(P - 3, 52); g.scale(2, 2); g.lineWidth = 1.7
  g.stroke(new Path2D('M8.25 3.25H4.5a2 2 0 0 0-2 2v6.25a2 2 0 0 0 2 2h6.25a2 2 0 0 0 2-2V7.75'))
  g.fillStyle = c.ink; g.beginPath(); g.roundRect(9.25, 1.75, 5, 5, 1.5); g.fill(); g.restore()
  g.textBaseline = 'middle'
  font(24, 560); g.fillStyle = c.ink; g.fillText('Insideout', P + 40, 69)
  font(20, 450); g.fillStyle = c.dim; g.textAlign = 'right'
  g.fillText(`${info.model}, ${info.chip}, ${f.ram(info.memoryTotal)}`, W - P, 69)
  g.textAlign = 'left'
  const cw = (W - P * 2) / 3, ch = 232, y0 = 128
  g.fillStyle = c.cell; g.beginPath(); g.roundRect(P, y0, cw * 3, ch * 2, 20); g.fill()
  g.save(); g.clip()
  READINGS.forEach((m, i) => {
    const x = P + (i % 3) * cw, y = y0 + Math.floor(i / 3) * ch, hue = (c as Record<string, string>)[m]
    g.strokeStyle = c.line; g.lineWidth = 1
    if (i % 3) { g.beginPath(); g.moveTo(x, y); g.lineTo(x, y + ch); g.stroke() }
    if (i > 2) { g.beginPath(); g.moveTo(x, y); g.lineTo(x + cw, y); g.stroke() }
    font(18, 500); g.fillStyle = c.dim; g.fillText(METRICS[m].title, x + 26, y + 38)
    const [n, u] = headline(m, s)
    font(46, 540); g.fillStyle = c.ink; g.fillText(n, x + 26, y + 86)
    const nw = g.measureText(n).width
    font(20, 480); g.fillStyle = c.dim; g.fillText(u, x + 34 + nw, y + 94)
    const p = livePoints(m, recent).slice(-90), v = (q: (typeof p)[number]) => q.v + (METRICS[m].stacked ? (q.v2 ?? 0) : 0)
    if (p.length < 2) return
    const max = ['cpu', 'gpu', 'memory'].includes(m) ? METRICS[m].max!(s) : niceMax(Math.max(...p.map(v)))
    const xy = p.map((q, k) => ({ x: x + (k / (p.length - 1)) * cw, y: y + ch - 6 - (Math.min(v(q), max) / max) * 88 }))
    const gr = g.createLinearGradient(0, y + ch - 96, 0, y + ch)
    gr.addColorStop(0, alpha(hue, 0.28)); gr.addColorStop(1, alpha(hue, 0))
    area(g, xy, y + ch, gr); trace(g, xy); g.strokeStyle = hue; g.lineWidth = 2.5; g.stroke()
  })
  g.restore()
  font(18, 450); g.fillStyle = c.dim
  g.fillText(`Up ${f.duration(s.uptimeSec)}, ${f.plural(s.cpu.processCount, 'process', 'processes')}`, P, H - 48)
  g.textAlign = 'right'; g.fillText(new Date(s.ts).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' }), W - P, H - 48); g.textAlign = 'left'
}
export const png = (cv: HTMLCanvasElement) => cv.toDataURL('image/png').split(',')[1]
