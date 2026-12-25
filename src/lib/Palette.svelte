<script lang="ts">
  import type { Page, SearchHit } from './types'
  import { api } from './api'
  import { store } from './store.svelte'
  import { ui } from './ui.svelte'
  import * as f from './format'
  import AppIcon from './AppIcon.svelte'
  import Icon, { type IconName } from './Icon.svelte'

  let { pages }: { pages: { page: Page; title: string; key?: string }[] } = $props()
  let q = $state('')
  let at = $state(0)
  let hits = $state.raw<SearchHit[]>([])
  let box = $state<HTMLDialogElement>()
  $effect(() => { box?.showModal() })
  $effect(() => {
    const query = q.trim()
    if (!query) { hits = []; return }
    const id = setTimeout(() => api.search(query).then((h) => { if (q.trim() === query) hits = h }, () => {}), 60)
    return () => clearTimeout(id)
  })
  interface Row { id: string; group: string | null; path: string | null; icon: IconName | null; name: string; note: string; key?: string; run: () => void }
  const rows = $derived.by((): Row[] => {
    const needle = q.trim().toLowerCase()
    const byApp = new Map<string, SearchHit[]>()
    for (const h of hits) byApp.set(h.appId, [...(byApp.get(h.appId) ?? []), h])
    const found = [...byApp.values()].flatMap((list) => list.slice(0, 4).map((h, i) => ({
      id: 'p' + h.pid, group: i ? null : h.appName, path: h.appPath, icon: null, name: h.process, note: h.limited ? `${h.pid}` : `${h.pid}  ·  ${f.mem(h.memory)}`,
      run: () => { store.focusApp = h.appId; if (h.appId === 'system') void store.save({ showSystemProcesses: true }); store.page = 'memory' },
    })))
    const go = pages.filter((p) => !needle || p.title.toLowerCase().includes(needle)).map((p, i) => ({
      id: p.page, group: i ? null : 'Go to', path: null, icon: p.page as IconName, name: p.title, note: '', key: p.key, run: () => (store.page = p.page),
    }))
    return needle ? [...go.slice(0, 3), ...found] : go
  })
  $effect(() => { void q; at = 0 })
  const cur = $derived(Math.min(at, rows.length - 1))
  function pick(r?: Row) { if (!r) return; ui.palette = false; r.run() }
  function key(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') { e.preventDefault(); at = Math.min(cur + 1, rows.length - 1) }
    else if (e.key === 'ArrowUp') { e.preventDefault(); at = Math.max(cur - 1, 0) }
    else if (e.key === 'Enter') pick(rows[cur])
    else return
    requestAnimationFrame(() => document.getElementById('opt-' + cur)?.scrollIntoView({ block: 'nearest' }))
  }
</script>
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog bind:this={box} onclose={() => (ui.palette = false)} onclick={(e) => { if (e.target === box) ui.palette = false }} aria-label="Find an app or process">
  <div class="in">
    <label><Icon name="search" /><!-- svelte-ignore a11y_autofocus --><input autofocus bind:value={q} onkeydown={key} placeholder="App, process or number" spellcheck="false" role="combobox" aria-expanded="true" aria-controls="opts" aria-activedescendant="opt-{cur}" /></label>
    <div class="list" id="opts" role="listbox" aria-label="Results">
      {#each rows as r, i (r.id)}
        {#if r.group}<div class="g">{#if r.path}<AppIcon path={r.path} size={14} />{/if}{r.group}</div>{/if}
        <button id="opt-{i}" role="option" aria-selected={i === cur} tabindex="-1" onpointermove={() => (at = i)} onclick={() => pick(r)}>
          {#if r.icon}<Icon name={r.icon} />{/if}<span class="clip">{r.name}</span><span class="note num">{r.note}</span>{#if r.key}<kbd>⌘{r.key}</kbd>{/if}
        </button>
      {:else}<p>Nothing running matches “{q}”.</p>{/each}
    </div>
  </div>
</dialog>
<style>
  dialog { width: 560px; max-width: calc(100vw - 48px); margin-top: 15vh; padding: 0; border: 0; border-radius: 14px; background: var(--raised); color: var(--ink); box-shadow: var(--shadow); animation: in 0.16s var(--ease); overflow: hidden; }
  dialog::backdrop { background: rgb(0 0 0 / 0.35); }
  @keyframes in { from { opacity: 0; transform: translateY(-6px) scale(0.985); } }
  label { display: flex; align-items: center; gap: 10px; height: 48px; padding: 0 16px; color: var(--ink-3); border-bottom: 1px solid var(--line); }
  input { flex: 1; border: 0; background: none; outline: none; font-size: 15px; color: var(--ink); }
  input::placeholder { color: var(--ink-4); }
  .list { max-height: 380px; overflow-y: auto; padding: 6px; }
  .g { display: flex; align-items: center; gap: 6px; padding: 8px 10px 4px; font-size: 12px; color: var(--ink-3); }
  button { display: flex; align-items: center; gap: 10px; width: 100%; height: 34px; padding: 0 10px; border-radius: 7px; color: var(--ink-2); }
  button[aria-selected='true'] { background: var(--active); color: var(--ink); }
  .note { margin-left: auto; font-size: 12px; color: var(--ink-3); white-space: pre; }
  p { padding: 20px; color: var(--ink-3); text-align: center; }
</style>
