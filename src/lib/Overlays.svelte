<script lang="ts">
  import { ui } from './ui.svelte'
  import { store } from './store.svelte'
  let busy = $state(false)
  let dialog = $state<HTMLDialogElement>()
  $effect(() => { if (ui.ask && dialog && !dialog.open) dialog.showModal() })
  async function go() {
    const a = ui.ask
    if (!a || busy) return
    busy = true
    try { await a.run(); if (a.done) store.say(a.done) } catch (e) { store.fail(e) }
    busy = false
    ui.ask = null
  }
  function focusFirst(n: HTMLElement) { n.querySelector('button')?.focus() }
  function arrows(e: KeyboardEvent) {
    if (e.key === 'Escape') { e.stopPropagation(); ui.menu = null }
    const d = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0
    if (!d) return
    e.preventDefault()
    const all = [...(e.currentTarget as HTMLElement).querySelectorAll('button')]
    all[(all.indexOf(document.activeElement as HTMLButtonElement) + d + all.length) % all.length].focus()
  }
</script>

{#if ui.menu}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="shade" onclick={() => (ui.menu = null)} oncontextmenu={(e) => { e.preventDefault(); ui.menu = null }}></div>
  <div class="menu" role="menu" tabindex="-1" style:left="{ui.menu.x}px" style:top="{ui.menu.y}px" use:focusFirst onkeydown={arrows}>
    {#each ui.menu.items as it}
      {#if it.sep}<hr />{/if}
      <button role="menuitem" class:danger={it.danger} onmousemove={(e) => e.currentTarget.focus()} onclick={() => { ui.menu = null; it.run() }}>{it.label}</button>
    {/each}
  </div>
{/if}

{#if ui.ask}
  <dialog bind:this={dialog} onclose={() => (ui.ask = null)} aria-labelledby="ask-title">
    <h2 id="ask-title">{ui.ask.title}</h2>
    <p>{ui.ask.body}</p>
    <div class="row">
      <button class="btn" onclick={() => (ui.ask = null)}>Cancel</button>
      <button class="btn {ui.ask.danger ? 'danger' : 'solid'}" onclick={go} disabled={busy}>{ui.ask.verb}</button>
    </div>
  </dialog>
{/if}

<div class="toast" class:show={store.error} role="status">{store.error ?? ''}</div>

<style>
  .shade { position: fixed; inset: 0; z-index: 40; }
  .menu {
    position: fixed; z-index: 41; width: 184px; padding: 4px; border-radius: 10px; background: var(--raised); box-shadow: var(--shadow);
    animation: pop 0.12s var(--ease); transform-origin: top;
  }
  .menu button { display: block; width: 100%; padding: 5px 9px; border-radius: 6px; color: var(--ink-2); outline: none; }
  .menu button:focus { background: var(--active); color: var(--ink); }
  .menu button.danger { color: var(--crit); }
  hr { border: 0; height: 1px; background: var(--line); margin: 4px -4px; }
  dialog {
    width: 372px; padding: 20px; border: 0; border-radius: 14px; background: var(--raised); color: var(--ink); box-shadow: var(--shadow);
    animation: pop 0.18s var(--ease);
  }
  dialog::backdrop { background: rgb(0 0 0 / 0.45); }
  h2 { font-size: 15px; letter-spacing: -0.012em; }
  dialog p { margin: 6px 0 20px; color: var(--ink-3); }
  .row { display: flex; justify-content: flex-end; gap: 8px; }
  @keyframes pop { from { opacity: 0; transform: scale(0.97); } }
  .toast {
    position: fixed; left: 50%; bottom: 24px; z-index: 60; max-width: 460px; padding: 9px 14px; border-radius: 10px; background: var(--raised);
    box-shadow: var(--shadow); color: var(--ink); translate: -50% 12px; opacity: 0; pointer-events: none; transition: 0.2s var(--ease);
  }
  .toast.show { opacity: 1; translate: -50% 0; }
</style>
