<script lang="ts">
  import type { SoundApp, SoundState } from '../lib/types'
  import { api } from '../lib/api'
  import { store } from '../lib/store.svelte'
  import Header from '../lib/Header.svelte'
  import AppIcon from '../lib/AppIcon.svelte'
  import Icon from '../lib/Icon.svelte'
  let st = $state.raw<SoundState | null>(null)
  let drag = $state<{ id: string; v: number } | null>(null)
  let inFlight = false
  let queued: SoundApp | null = null
  $effect(() => { void store.snap; if (!drag && !inFlight) api.sound().then((x) => { if (!drag && !inFlight) st = x }, (e) => store.fail(e)) })
  // Send one change at a time and keep only the newest, so a drag never floods the audio engine.
  async function send(a: SoundApp) {
    if (st) st = { ...st, apps: st.apps.map((x) => (x.id === a.id ? a : x)) }
    if (inFlight) { queued = a; return }
    inFlight = true
    try { const next = await api.setSound(a.id, a.volume, a.muted); if (!queued && !drag) st = next }
    catch (e) { store.fail(e); st = await api.sound().catch(() => st) }
    inFlight = false
    if (queued) { const q = queued; queued = null; void send(q) }
  }
</script>
<Header title="Sound" />
<div class="page">
  <div class="top"><h2>{st?.outputDevice ?? 'Output'}</h2><p class="dim">{st?.masterVolume != null ? `Mac volume ${Math.round(st.masterVolume)}%. ` : ''}Each app keeps its own level under it.</p></div>
  {#if st?.error}<p class="err"><Icon name="warn" />{st.error}</p>{/if}
  {#if st && !st.supported}<p class="dim">Volume for each app isn’t available on this Mac.</p>
  {:else}
    {#each st?.apps ?? [] as a (a.id)}
      {@const v = drag?.id === a.id ? drag.v : a.volume}
      <div class="row" class:muted={a.muted}>
        <AppIcon path={a.path} name={a.name} size={28} />
        <div class="who"><span class="clip">{a.name}</span><small>{a.muted ? 'Muted' : a.playing ? 'Playing' : 'Quiet'}</small></div>
        <button class="iconbtn" aria-label="{a.muted ? 'Unmute' : 'Mute'} {a.name}" aria-pressed={a.muted} onclick={() => send({ ...a, muted: !a.muted })}><Icon name={a.muted ? 'muted' : 'sound'} /></button>
        <input type="range" min="0" max="100" value={v} aria-label="{a.name} volume" style:--v="{v}%"
          oninput={(e) => { const n = +e.currentTarget.value; drag = { id: a.id, v: n }; void send({ ...a, volume: n, muted: false }) }} onchange={() => (drag = null)} />
        <span class="num r">{Math.round(v)}%</span>
      </div>
    {:else}<p class="dim">Nothing is playing. Start a song or a call and its app shows up here.</p>{/each}
  {/if}
  <p class="note">The first time you turn an app down, macOS asks to let Insideout capture system audio. Audio is adjusted as it plays on your Mac. Nothing is recorded.</p>
</div>
<style>
  .page { flex: 1; overflow-y: auto; padding: 26px 20px 28px; }
  .top { margin-bottom: 18px; }
  h2 { font-size: 24px; letter-spacing: -0.024em; font-weight: 540; }
  .top p { font-size: 14px; margin-top: 4px; }
  .row { display: grid; grid-template-columns: 28px minmax(120px, 1fr) 26px minmax(160px, 320px) 44px; gap: 14px; align-items: center; height: 58px; border-bottom: 1px solid var(--line); }
  .who { min-width: 0; display: grid; font-weight: 520; }
  small { font-size: 12px; color: var(--ink-3); font-weight: 450; }
  .muted input { opacity: 0.45; }
  .r { text-align: right; color: var(--ink-2); }
  input { appearance: none; -webkit-appearance: none; width: 100%; height: 20px; margin: 0; background: none; }
  input::-webkit-slider-runnable-track { height: 4px; border-radius: 2px; background: linear-gradient(to right, var(--ink) var(--v), var(--track) var(--v)); }
  input::-webkit-slider-thumb { -webkit-appearance: none; width: 16px; height: 16px; margin-top: -6px; border-radius: 50%; background: #fff; box-shadow: 0 0 0 0.5px rgb(0 0 0 / 0.25), 0 1px 4px rgb(0 0 0 / 0.35); }
  .note { margin-top: 20px; font-size: 12px; color: var(--ink-3); max-width: 60ch; }
  .err { display: flex; gap: 8px; color: var(--warn); margin-bottom: 12px; }
</style>
