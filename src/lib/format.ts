const UNITS = ['B', 'KB', 'MB', 'GB', 'TB']

function scale(n: number, base: number): [string, string] {
  let i = 0
  let v = Math.max(0, n)
  while (v >= base * 0.9995 && i < UNITS.length - 1) { v /= base; i++ }
  const digits = i < 2 ? 0 : i === 2 ? 0 : v < 100 ? 1 : 0
  return [v.toFixed(digits), UNITS[i]]
}
/** Memory uses 1024, like Activity Monitor. */
export const memParts = (n: number) => scale(n, 1024)
export const mem = (n: number) => memParts(n).join(' ')
/** Installed memory is a whole number. */
export const ram = (n: number) => mem(n).replace('.0 ', ' ')
/** Storage and network use 1000, like Finder. */
export function sizeParts(n: number): [string, string] {
  const [v, u] = scale(n, 1000)
  return u === 'MB' && n < 1e7 ? [(n / 1e6).toFixed(1), u] : [v, u]
}
export const size = (n: number) => sizeParts(n).join(' ')
export const rateParts = (n: number): [string, string] => {
  if (n < 1000) return ['0', 'KB/s']
  const [v, u] = sizeParts(n)
  return [v, u + '/s']
}
export const rate = (n: number) => rateParts(n).join(' ')
export const pct = (n: number, d = 0) => `${(d === 0 && n > 0 && n < 0.5 ? 0 : n).toFixed(d)}%`
/** Shares of the whole machine are often small, so keep one decimal under ten. */
export const share = (n: number) => (n >= 9.95 ? n.toFixed(0) : n < 0.05 ? '0' : n.toFixed(1)) + '%'
export const watts = (n: number) => (n < 0.05 ? '0 W' : `${n < 10 ? n.toFixed(1) : n.toFixed(0)} W`)
export const temp = (c: number, unit: 'c' | 'f' = 'c') => `${Math.round(unit === 'f' ? c * 1.8 + 32 : c)}°`

export function duration(sec: number): string {
  if (sec < 60) return `${Math.floor(sec)}s`
  const m = Math.floor(sec / 60)
  if (m < 60) return `${m}m`
  const h = Math.floor(m / 60)
  if (h < 24) return m % 60 ? `${h}h ${m % 60}m` : `${h}h`
  const d = Math.floor(h / 24)
  return h % 24 ? `${d}d ${h % 24}h` : `${d}d`
}
export const plural = (n: number, one: string, many = one + 's') => `${n.toLocaleString()} ${n === 1 ? one : many}`

const time = new Intl.DateTimeFormat(undefined, { hour: 'numeric', minute: '2-digit' })
const day = new Intl.DateTimeFormat(undefined, { weekday: 'short', day: 'numeric', month: 'short' })
export const clock = (t: number) => time.format(t)
export const dayOf = (t: number) => day.format(t)
export function when(t: number, now = Date.now()): string {
  const s = (now - t) / 1000
  if (s < 60) return 'just now'
  if (s < 3600) return `${Math.floor(s / 60)}m ago`
  return new Date(t).toDateString() === new Date(now).toDateString() ? clock(t) : `${dayOf(t)}, ${clock(t)}`
}
