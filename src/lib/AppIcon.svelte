<script lang="ts" module>
  import { api } from './api'
  const cache = new Map<string, Promise<string>>()
  const load = (p: string) => cache.get(p) ?? (cache.set(p, api.icon(p)), cache.get(p)!)
</script>
<script lang="ts">
  import Icon from './Icon.svelte'
  let { path, name = '', size = 20 }: { path: string | null; name?: string; size?: number } = $props()
  let src = $state<string | null>(null)
  $effect(() => {
    const p = path
    src = null
    if (p) load(p).then((u) => { if (p === path) src = u }, () => {})
  })
</script>
{#if src}<img {src} alt="" width={size} height={size} draggable="false" />
{:else}<span class="blank" style:width="{size}px" style:height="{size}px"><Icon name={name === 'macOS' ? 'settings' : 'projects'} size={size * 0.62} /></span>{/if}
<style>
  img { display: block; flex: none; }
  .blank { display: grid; place-items: center; flex: none; border-radius: 24%; background: var(--active); color: var(--ink-3); }
</style>
