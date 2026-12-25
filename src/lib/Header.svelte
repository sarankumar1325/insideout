<script lang="ts">
  import type { Snippet } from 'svelte'
  import { ui } from './ui.svelte'
  import Icon from './Icon.svelte'
  let { title, children }: { title: string; children?: Snippet } = $props()
</script>
<header data-tauri-drag-region>
  <h1>{title}</h1>
  <div class="mid" data-tauri-drag-region>{@render children?.()}</div>
  <button class="iconbtn" aria-label="Export a share card" title="Export a share card (⌘E)" onclick={() => (ui.share = true)}><Icon name="share" /></button>
</header>
<style>
  header { display: flex; align-items: center; gap: 8px; height: 46px; padding: 0 12px 0 20px; border-bottom: 1px solid var(--line); flex: none; }
  h1 { font-size: 13px; font-weight: 540; pointer-events: none; }
  .mid { flex: 1; display: flex; justify-content: flex-end; align-items: center; gap: 8px; height: 100%; }
</style>
