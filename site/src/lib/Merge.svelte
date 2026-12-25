<script lang="ts">
  import { onMount } from 'svelte'
  // One browser, 38 processes. Sizes in MB, adding up to the 6.8 GB on the right.
  const NAMES = ['Browser', 'Helper (GPU)', 'Network Service', 'Audio Service']
  const big = [920, 610, 214, 96]
  const rest = [412, 388, 341, 301, 287, 264, 251, 238, 226, 214, 203, 192, 181, 173, 164, 156, 149, 141, 134, 126, 119, 112, 104, 97, 91, 84, 78, 71, 64, 58, 52, 46, 41, 34]
  const all = [...big, ...rest]
  const total = all.reduce((a, b) => a + b, 0)
  const cells = all.map((mb, i) => ({ mb, name: NAMES[i] ?? 'Helper (Renderer)', pid: 4182 + i * 37 }))
  let one = $state(false)
  let w = $state(0)
  let el: HTMLElement
  const cols = $derived(w > 700 ? 4 : w > 420 ? 3 : 2)
  const ROW = $derived(cols === 2 ? 26 : 34), H = $derived(Math.ceil(cells.length / cols) * ROW)
  const gb = (mb: number) => (mb / 1000).toFixed(1)
  const PARTS = [['34 renderers, one for each tab or extension', rest.reduce((a, b) => a + b, 0)], ['Browser', big[0]], ['Helper (GPU)', big[1]], ['Network Service', big[2]], ['Audio Service', big[3]]] as const
  const starts = cells.map((_, i) => all.slice(0, i).reduce((a, b) => a + b, 0) / total)
  onMount(() => {
    const io = new IntersectionObserver(([e]) => { if (e.isIntersecting) { io.disconnect(); setTimeout(() => (one = true), 900) } }, { threshold: 0.6 })
    io.observe(el)
    return () => io.disconnect()
  })
</script>

<div class="box" bind:this={el}>
  <div class="top">
    <div class="sw" role="group" aria-label="How to show the browser">
      <button aria-pressed={!one} onclick={() => (one = false)}>By process</button><button aria-pressed={one} onclick={() => (one = true)}>By app</button>
    </div>
    <p class="num">{one ? '1 app' : '38 processes'}</p>
  </div>
  <div class="field" bind:clientWidth={w} style:height="{H}px" class:one>
    {#each cells as c, i}
      {@const x = (i % cols) * (w / cols)}
      {@const y = Math.floor(i / cols) * ROW}
      <div class="cell num" style:width="{w / cols - 16}px" style:transform="translate({x}px,{y}px)" style:transition-delay="{one ? 0 : 160 + i * 6}ms"><span>{c.name}</span><b>{c.mb} MB</b></div>
      <i style:width="{w}px" style:transform={one ? `translate(${starts[i] * w}px, 72px) scale(${Math.max(0, (c.mb / total) - 1 / Math.max(w, 1))}, 1)` : `translate(${x}px, ${y + 21}px) scale(${(c.mb / 920) * ((w / cols - 16) / Math.max(w, 1))}, 0.0625)`} style:transition-delay="{i * 9}ms"></i>
    {/each}
    <div class="sum"><span>Web Browser</span><strong class="num">{gb(total)}<small>GB</small></strong></div>
    <ul class="parts num">{#each PARTS as [n, mb]}<li><span>{n}</span><b>{gb(mb)} GB</b></li>{/each}</ul>
  </div>
</div>

<style>
  .box { border-radius: 16px; background: var(--panel); box-shadow: inset 0 0 0 1px var(--line); padding: 20px 24px 28px; }
  .top { display: flex; justify-content: space-between; align-items: center; margin-bottom: 24px; }
  .top p { font-size: 14px; color: var(--ink-3); }
  .sw { display: flex; padding: 2px; border-radius: 9px; box-shadow: inset 0 0 0 1px var(--line); }
  .sw button { height: 32px; padding: 0 14px; border-radius: 7px; font-size: 13px; font-weight: 500; color: var(--ink-3); transition: background-color 0.14s, color 0.14s; }
  .sw button[aria-pressed='true'] { background: rgb(255 255 255 / 0.09); color: var(--ink); }
  .field { position: relative; }
  .cell { position: absolute; display: flex; justify-content: space-between; gap: 8px; font-size: 12px; line-height: 20px; color: var(--ink-3); transition: opacity 0.3s; }
  .cell span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .cell b { font-weight: 450; color: var(--ink-2); white-space: nowrap; }
  .one .cell { opacity: 0; }
  i { position: absolute; left: 0; top: 0; height: 48px; background: var(--memory); transform-origin: 0 0; transition: transform 0.9s var(--ease); }
  .sum { position: absolute; left: 0; right: 0; top: 0; height: 56px; display: flex; justify-content: space-between; align-items: flex-end; opacity: 0; translate: 0 8px; transition: opacity 0.2s, translate 0.2s; }
  .parts { position: absolute; left: 0; right: 0; top: 144px; opacity: 0; translate: 0 8px; transition: opacity 0.2s, translate 0.2s; pointer-events: none; }
  .parts li { display: flex; justify-content: space-between; gap: 16px; padding: 8px 0; font-size: 14px; line-height: 20px; color: var(--ink-2); border-bottom: 1px solid var(--line); }
  .parts b { font-weight: 500; color: var(--ink); white-space: nowrap; }
  .one .sum, .one .parts { opacity: 1; translate: 0; transition: opacity 0.5s 0.55s, translate 0.6s 0.55s var(--ease); }
  .sum span { font-size: 20px; font-weight: 500; letter-spacing: -0.015em; }
  .sum strong { font-size: 56px; line-height: 1; font-weight: 520; letter-spacing: -0.035em; }
  .sum small { font-size: 22px; color: var(--ink-3); margin-left: 6px; letter-spacing: -0.01em; }
</style>
