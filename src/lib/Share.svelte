<script lang="ts">
  import { api } from './api'
  import { drawCard, png } from './card'
  import { store } from './store.svelte'
  import { ui } from './ui.svelte'
  import Segmented from './Segmented.svelte'
  let look = $state<'dark' | 'light'>('dark')
  let cv: HTMLCanvasElement
  let box: HTMLDialogElement
  $effect(() => { box.showModal() })
  // Frozen when opened, so the picture you see is the picture you get.
  const snap = store.snap!, recent = store.recent
  $effect(() => drawCard(cv, snap, recent, store.info!, look === 'light'))
  async function out(fn: () => Promise<unknown>, done: (r: unknown) => string) {
    try { store.say(done(await fn())); ui.share = false } catch (e) { store.fail(e) }
  }
</script>
<dialog bind:this={box} onclose={() => (ui.share = false)} aria-labelledby="share-t">
  <h2 id="share-t">Share card</h2>
  <p>Readings only. No app names, and nothing that identifies your Mac.</p>
  <canvas bind:this={cv} aria-label="Preview of the share card"></canvas>
  <div class="row">
    <Segmented label="Look" bind:value={look} options={[['dark', 'Dark'], ['light', 'Light']]} />
    <span></span>
    <button class="btn" onclick={() => (ui.share = false)}>Cancel</button>
    <button class="btn" onclick={() => out(() => api.copyPng(png(cv)), () => 'Copied the card')}>Copy</button>
    <button class="btn solid" onclick={() => out(() => api.savePng(png(cv), `Insideout ${new Date().toISOString().slice(0, 10)}.png`), (p) => `Saved to ${p}`)}>Save image</button>
  </div>
</dialog>
<style>
  dialog { width: 640px; padding: 20px; border: 0; border-radius: 14px; background: var(--raised); color: var(--ink); box-shadow: var(--shadow); }
  dialog::backdrop { background: rgb(0 0 0 / 0.45); }
  h2 { font-size: 15px; } p { color: var(--ink-3); margin: 3px 0 14px; }
  canvas { width: 100%; aspect-ratio: 1200 / 675; border-radius: 10px; box-shadow: 0 0 0 1px var(--line); display: block; }
  .row { display: flex; gap: 8px; margin-top: 16px; } .row span { flex: 1; }
</style>
