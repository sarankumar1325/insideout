<script lang="ts">
  import type { DevServer, Project } from '../lib/types'
  import { api } from '../lib/api'
  import { store } from '../lib/store.svelte'
  import { ui } from '../lib/ui.svelte'
  import * as f from '../lib/format'
  import Header from '../lib/Header.svelte'
  let list = $state.raw<Project[] | null>(null)
  const load = () => api.projects().then((p) => (list = p), (e) => store.fail(e))
  $effect(() => { void store.snap; void load() })
  const all = $derived((list ?? []).flatMap((p) => p.servers))
  const idle = $derived(all.filter((s) => s.idle))
  const sum = (x: DevServer[]) => f.mem(x.reduce((n, s) => n + s.memory, 0))
  function stop(servers: DevServer[], what: string) {
    ui.ask = {
      title: `Stop ${what}?`, verb: 'Stop', danger: false,
      body: `This closes ${servers.map((s) => s.ports.length ? `port ${s.ports.join(', ')}` : s.command).join('; ')} and frees about ${sum(servers)}.`,
      run: async () => { for (const s of servers) await api.processAction(s.pid, s.startTime, 'quit'); setTimeout(load, 600) },
    }
  }
</script>
<Header title="Projects">{#if all.length > 1}<button class="btn" onclick={() => stop(all, 'every dev server')}>Stop all…</button>{/if}</Header>
<div class="page">
  <div class="top">
    <div>
      <h2>{list === null ? 'Looking for dev servers…' : all.length ? `${f.plural(all.length, 'dev server')} running` : 'No dev servers running'}</h2>
      <p class="dim">{idle.length ? `${idle.length} idle, holding ${sum(idle)}.` : all.length ? `All of them are working. Together they hold ${sum(all)}.` : 'Start one in any project folder and it shows up here with its port.'}</p>
    </div>
    {#if idle.length}<button class="btn solid" onclick={() => stop(idle, f.plural(idle.length, 'idle server'))}>Stop idle servers…</button>{/if}
  </div>
  {#each list ?? [] as p (p.id)}
    <section>
      <div class="p"><h3 class="clip">{p.name}</h3><button class="path clip" title="Show in Finder" onclick={() => api.reveal(p.path).catch((e) => store.fail(e))}>{p.path.replace(/^\/Users\/[^/]+/, '~')}</button></div>
      {#each p.servers as s (s.pid)}
        <div class="row">
          <span class="rt">{s.runtime}</span>
          <span class="cmd clip" title={s.command}>{s.command}</span>
          <span class="ports num">{s.ports.map((x) => ':' + x).join(' ') || '–'}</span>
          <span class="num dim">{s.idle ? 'Idle' : f.share(s.cpu)}</span>
          <span class="num r">{f.mem(s.memory)}</span>
          <span class="num dim r">{f.duration(s.uptimeSec)}</span>
          <button class="btn" onclick={() => stop([s], `${p.name}${s.ports[0] ? ` on port ${s.ports[0]}` : ''}`)}>Stop…</button>
        </div>
      {/each}
    </section>
  {/each}
</div>
<style>
  .page { flex: 1; overflow-y: auto; padding: 26px 20px 28px; }
  .top { display: flex; justify-content: space-between; align-items: center; gap: 24px; margin-bottom: 24px; }
  h2 { font-size: 24px; letter-spacing: -0.024em; font-weight: 540; }
  .top p { font-size: 14px; margin-top: 4px; }
  section { border-top: 1px solid var(--line); padding: 12px 0; }
  .p { display: flex; align-items: baseline; gap: 10px; min-width: 0; }
  h3 { font-size: 14px; font-weight: 540; }
  .path { font-size: 12px; color: var(--ink-3); }
  .path:hover { color: var(--ink); }
  .row { display: grid; grid-template-columns: 56px minmax(0, 1fr) minmax(56px, auto) 48px 72px 64px 62px; gap: 14px; align-items: center; height: 40px; }
  .rt { color: var(--ink-2); font-weight: 500; }
  .cmd { color: var(--ink-3); font-size: 12.5px; }
  .ports { font-weight: 560; }
  .r { text-align: right; }
</style>
