<script lang="ts">
  let { on, set, label }: { on: boolean; set: (v: boolean) => void; label: string } = $props()
</script>
<button role="switch" aria-checked={on} aria-label={label} onclick={() => set(!on)}><i></i></button>
<style>
  button { width: 32px; height: 19px; padding: 2px; border-radius: 10px; background: var(--track); flex: none; transition: background 0.16s; }
  button[aria-checked='true'] { background: var(--accent); }
  i { display: block; width: 15px; height: 15px; border-radius: 50%; background: #fff; box-shadow: 0 1px 2px rgb(0 0 0 / 0.3); transition: translate 0.2s var(--ease); }
  button[aria-checked='true'] i { translate: 13px; }
</style>
