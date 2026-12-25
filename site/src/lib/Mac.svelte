<script lang="ts">
  import { onMount } from 'svelte'
  import wallpaper from '../assets/wallpaper.webp'
  import still from '../assets/hero-still.webp'

  // The island tells its host how big its window should be, exactly as it does in the Mac app.
  let notch = $state<HTMLIFrameElement>(), main = $state<HTMLIFrameElement>()
  let size = $state({ w: 179, h: 32 })
  let live = $state(false), mode = $state('rest'), touched = $state(false)
  let stage: HTMLElement
  const now = new Intl.DateTimeFormat('en', { weekday: 'short', hour: 'numeric', minute: '2-digit' }).format(new Date())

  onMount(() => {
    const wide = matchMedia('(min-width: 1000px)')
    const set = () => (live = wide.matches)
    set()
    wide.addEventListener('change', set)
    const say = (e: MessageEvent) => {
      if (e.data?.insideout === 'notch' && e.source === notch?.contentWindow) {
        size = { w: e.data.width, h: e.data.height }
        mode = e.data.state
      } else if (e.data?.insideout === 'page' && e.data.page) main?.contentWindow?.postMessage({ fire: 'navigate', payload: e.data.page }, '*')
    }
    addEventListener('message', say)
    return () => { wide.removeEventListener('change', set); removeEventListener('message', say) }
  })
  const toggle = () => { touched = true; notch?.contentWindow?.postMessage({ fire: 'notch:toggle', payload: null }, '*') }
  // Open once by itself, so a visitor sees what the notch does before finding it.
  function ready() { setTimeout(() => { if (!touched && mode === 'rest' && !matchMedia('(prefers-reduced-motion: reduce)').matches) notch?.contentWindow?.postMessage({ fire: 'notch:toggle', payload: null }, '*') }, 1400) }
  const away = () => { if (mode === 'open') notch?.contentWindow?.postMessage({ fire: 'notch:dismiss', payload: null }, '*') }
</script>

<div class="lid" bind:this={stage}>
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="screen" style:background-image="url({wallpaper})" onclick={away}>
    {#if live}
      <div class="menubar" aria-hidden="true"><b>Insideout</b><span>File</span><span>Edit</span><span>Window</span><span>Help</span><i></i><span class="num">34%&ensp;72%</span><span>{now}</span></div>
      <iframe class="main" bind:this={main} src="./demo/index.html" title="Live demo of the Insideout window, with sample data"></iframe>
      <div class="hw" aria-hidden="true"></div>
      <iframe class="notch" bind:this={notch} onload={ready} src="./demo/notch.html" title="Live demo of the Insideout island, with sample data" style:width="{size.w}px" style:height="{size.h}px"></iframe>
    {:else}<img src={still} alt="The Insideout island open under a MacBook notch, over the main window" width="1640" height="1180" />{/if}
  </div>
</div>
{#if live}
  <p class="hint"><button onclick={toggle}>{mode === 'open' ? 'Close the island' : 'Open the island'}</button> or move your pointer to the notch. This is the app’s real interface, running on sample data</p>
{/if}

<style>
  .lid { padding: 10px 10px 0; border-radius: 28px 28px 0 0; background: #000; box-shadow: 0 0 0 1px #3a3c42, 0 0 0 3px #1a1b1e, 0 0 0 4px #2c2e33; -webkit-mask-image: linear-gradient(#000 82%, transparent); mask-image: linear-gradient(#000 82%, transparent); }
  .screen { position: relative; height: 820px; border-radius: 18px 18px 0 0; overflow: hidden; background-size: cover; background-position: 50% 30%; }
  .menubar { display: flex; align-items: center; gap: 20px; height: 33px; padding: 0 20px; font-size: 13px; font-weight: 450; color: #fff; background: rgb(12 18 34 / 0.22); }
  .menubar b { font-weight: 600; }
  .menubar i { flex: 1; }
  .hw { position: absolute; top: 0; left: 50%; width: 179px; height: 32px; margin-left: -89.5px; background: #000; border-radius: 0 0 9px 9px; }
  iframe { border: 0; position: absolute; left: 50%; color-scheme: dark; }
  .main { top: 148px; width: 1060px; max-width: calc(100% - 64px); height: 720px; translate: -50% 0; border-radius: 12px; background: #090a0b; box-shadow: 0 0 0 1px rgb(255 255 255 / 0.12), 0 32px 80px rgb(4 6 14 / 0.6); }
  .notch { top: 0; translate: -50% 0; background: transparent; }
  .hint { position: relative; margin-top: 20px; text-align: center; font-size: 14px; color: var(--ink-3); }
  .hint button { color: var(--ink); text-decoration: underline; text-decoration-color: var(--line-2); text-underline-offset: 4px; }
  .hint button:hover { text-decoration-color: var(--ink); }
  @media (max-width: 999px) {
    .lid { padding: 6px 6px 0; border-radius: 18px 18px 0 0; -webkit-mask-image: none; mask-image: none; }
    .screen { height: auto; border-radius: 12px 12px 0 0; }
  }
</style>
