/** Size a canvas for the screen and return a cleared context in CSS pixels. */
export function prep(c: HTMLCanvasElement): [CanvasRenderingContext2D, number, number] | null {
  const w = c.clientWidth, h = c.clientHeight, d = devicePixelRatio || 1
  if (!w || !h) return null
  if (c.width !== Math.round(w * d) || c.height !== Math.round(h * d)) { c.width = Math.round(w * d); c.height = Math.round(h * d) }
  const g = c.getContext('2d')!
  g.setTransform(d, 0, 0, d, 0, 0)
  g.clearRect(0, 0, w, h)
  return [g, w, h]
}
export const token = (el: Element, name: string) => getComputedStyle(el).getPropertyValue(name).trim()
export function alpha(hex: string, a: number) {
  const n = parseInt(hex.slice(1), 16)
  return `rgb(${n >> 16} ${(n >> 8) & 255} ${n & 255} / ${a})`
}
export function niceMax(v: number): number {
  if (v <= 0) return 1
  const e = 10 ** Math.floor(Math.log10(v))
  for (const m of [1, 2, 4, 5, 10]) if (v <= m * e) return m * e
  return 10 * e
}
export interface XY { x: number; y: number }
/** Split where samples are missing, so sleep shows as a gap and not a straight line. */
export function segments<T extends { t: number }>(pts: T[], gap: number): T[][] {
  const out: T[][] = []
  let cur: T[] = []
  for (const p of pts) {
    if (cur.length && p.t - cur[cur.length - 1].t > gap) { out.push(cur); cur = [] }
    cur.push(p)
  }
  if (cur.length) out.push(cur)
  return out
}
export function trace(g: CanvasRenderingContext2D, pts: XY[]) {
  g.beginPath()
  pts.forEach((p, i) => (i ? g.lineTo(p.x, p.y) : g.moveTo(p.x, p.y)))
}
export function area(g: CanvasRenderingContext2D, pts: XY[], base: number, fill: string | CanvasGradient) {
  if (pts.length < 2) return
  trace(g, pts)
  g.lineTo(pts[pts.length - 1].x, base)
  g.lineTo(pts[0].x, base)
  g.closePath()
  g.fillStyle = fill
  g.fill()
}
