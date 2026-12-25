export type Box = { w: number; h: number; r: number; e: number } // width, height, bottom radius, shoulder flare
const KEYS = ['w', 'h', 'r', 'e'] as const

/** A small spring that only runs while something is moving. */
export function spring(start: Box, paint: (b: Box) => void) {
  let cur = { ...start }, vel: Box = { w: 0, h: 0, r: 0, e: 0 }, goal = { ...start }
  let k = 320, c = 30, raf = 0, last = 0
  let settled: (() => void) | null = null
  const still = matchMedia('(prefers-reduced-motion: reduce)')
  function finish() { raf = 0; cur = { ...goal }; vel = { w: 0, h: 0, r: 0, e: 0 }; paint(cur); const f = settled; settled = null; f?.() }
  function step(now: number) {
    let dt = Math.min(0.032, (now - last) / 1000 || 0.008)
    last = now
    let moving = false
    for (const n = Math.ceil(dt / 0.004), h = dt / n, i = { v: 0 }; i.v < n; i.v++)
      for (const p of KEYS) { vel[p] += (k * (goal[p] - cur[p]) - c * vel[p]) * h; cur[p] += vel[p] * h }
    for (const p of KEYS) if (Math.abs(goal[p] - cur[p]) > 0.15 || Math.abs(vel[p]) > 3) moving = true
    if (!moving) return finish()
    paint(cur)
    raf = requestAnimationFrame(step)
  }
  return {
    to(b: Box, stiffness: number, damping: number, done?: () => void) {
      goal = { ...b }; k = stiffness; c = damping; settled = done ?? null
      if (still.matches) { cancelAnimationFrame(raf); finish(); return }
      if (!raf) { last = performance.now(); raf = requestAnimationFrame(step) }
    },
    jump(b: Box) { cancelAnimationFrame(raf); goal = { ...b }; settled = null; finish() },
  }
}

/**
 * The island outline, centred on `cx`. The top corners flare outward, the way the bezel meets the menu bar,
 * and the bottom corners are continuous curves instead of plain arcs.
 */
export function outline(cx: number, { w, h, r, e }: Box): string {
  const l = cx - w / 2, x = cx + w / 2
  const rr = Math.max(0, Math.min(r, h / 2, w / 2)), k = rr * 0.3, s = Math.max(0, Math.min(e, h / 2))
  return `M${l - s} 0H${x + s}Q${x} 0 ${x} ${s}V${h - rr}C${x} ${h - k} ${x - k} ${h} ${x - rr} ${h}H${l + rr}C${l + k} ${h} ${l} ${h - k} ${l} ${h - rr}V${s}Q${l} 0 ${l - s} 0Z`
}
