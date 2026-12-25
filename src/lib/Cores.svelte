<script lang="ts">
  let { cores, perf }: { cores: number[]; perf: number } = $props()
</script>
<div class="cores" role="img" aria-label="Load on each of {cores.length} cores">
  {#each cores as c, i}
    <div class="core" class:first={i === cores.length - perf && perf > 0} title="Core {i + 1}: {c.toFixed(0)}%"><i style:height="{Math.max(3, c)}%"></i></div>
  {/each}
</div>
<style>
  .cores { display: flex; gap: 3px; height: 36px; margin-bottom: 20px; }
  .core { flex: 1; display: flex; align-items: flex-end; border-radius: 4px; background: var(--track); overflow: hidden; }
  .core.first { margin-left: 9px; }
  .core i { display: block; width: 100%; background: var(--cpu); }
</style>
