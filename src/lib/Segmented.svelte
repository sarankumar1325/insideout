<script lang="ts" generics="T extends string">
  let { options, value = $bindable(), label, onchange }: { options: [T, string][]; value: T; label: string; onchange?: (v: T) => void } = $props()
  const i = $derived(Math.max(0, options.findIndex(([v]) => v === value)))
  function key(e: KeyboardEvent) {
    const d = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0
    if (!d) return
    e.preventDefault()
    pick(options[(i + d + options.length) % options.length][0])
    ;(e.currentTarget as HTMLElement).querySelectorAll('button')[(i + d + options.length) % options.length]?.focus()
  }
  function pick(v: T) { value = v; onchange?.(v) }
</script>
<div class="seg" role="radiogroup" aria-label={label} tabindex="-1" onkeydown={key} style:--n={options.length} style:--i={i}>
  {#each options as [v, text]}
    <button role="radio" aria-checked={v === value} tabindex={v === value ? 0 : -1} onclick={() => pick(v)}>{text}</button>
  {/each}
</div>
<style>
  .seg { position: relative; display: grid; grid-template-columns: repeat(var(--n), 1fr); height: 28px; padding: 2px; border-radius: 8px; box-shadow: inset 0 0 0 1px var(--line); }
  .seg::before {
    content: ''; position: absolute; top: 2px; bottom: 2px; left: 2px; width: calc((100% - 4px) / var(--n)); translate: calc(100% * var(--i));
    border-radius: 6px; background: var(--active); transition: translate 0.24s var(--ease);
  }
  button { position: relative; padding: 0 11px; font-size: 12px; font-weight: 500; color: var(--ink-3); text-align: center; border-radius: 6px; white-space: nowrap; }
  button:hover { color: var(--ink-2); }
  button[aria-checked='true'] { color: var(--ink); }
</style>
