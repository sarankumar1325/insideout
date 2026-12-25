<script lang="ts">
  import { onMount } from 'svelte'
  import { REPO } from './links'
  import icon from './assets/icon.webp'
  import peek from './assets/peek.webp'
  import open from './assets/open.webp'
  import history from './assets/history.webp'
  import projects from './assets/projects.webp'
  import sensors from './assets/sensors.webp'
  import Dither from './lib/Dither.svelte'
  import Mac from './lib/Mac.svelte'
  import Merge from './lib/Merge.svelte'

  const LINKS = [['island', 'Island'], ['features', 'Features'], ['light', 'Built in Rust'], ['install', 'Build it']]
  let y = $state(0), here = $state(''), menu = $state(false)
  onMount(() => {
    // The link for the section in the middle of the window is the current one.
    const o = new IntersectionObserver((es) => { for (const e of es) if (e.isIntersecting) here = e.target.id; else if (here === e.target.id) here = '' }, { rootMargin: '-45% 0px -54% 0px' })
    for (const [id] of LINKS) o.observe(document.getElementById(id)!)
    return () => o.disconnect()
  })

  const STEPS = [
    ['Get the code', 'git clone https://github.com/sarankumar1325/insideout && cd insideout'],
    ['Build it, a few minutes the first time', 'pnpm install && pnpm app'],
    ['Put it in Applications', 'cp -R src-tauri/target/release/bundle/macos/Insideout.app /Applications/'],
    ['Open it', 'open /Applications/Insideout.app'],
  ]
  let copied = $state(false)
  async function copy() {
    await navigator.clipboard.writeText(STEPS.map((s) => s[1]).join('\n'))
    copied = true
    setTimeout(() => (copied = false), 1800)
  }
  const MORE = ['Search any process', 'Alerts that name the app', 'Quit, restart or pause', 'Energy in watts', 'Volume for each app (in testing)', 'Light and dark']
</script>

{#snippet gh()}<svg width="18" height="18" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true"><path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82a7.6 7.6 0 0 1 4 0c1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8 8 0 0 0 16 8c0-4.42-3.58-8-8-8"/></svg>{/snippet}

<svelte:window bind:scrollY={y} onkeydown={(e) => e.key === 'Escape' && (menu = false)} />

<header class={{ solid: y > 8 || menu }}>
  <div class="wrap bar">
    <a class="brand" href="#top"><img src={icon} alt="" width="28" height="28" />Insideout</a>
    <nav id="menu" aria-label="Main" class={{ open: menu }}>{#each LINKS as [id, name]}<a href="#{id}" aria-current={here === id ? 'true' : undefined} onclick={() => (menu = false)}>{name}</a>{/each}</nav>
    <div class="end">
      <a class="btn small" href={REPO}>{@render gh()}GitHub</a>
      <button class="burger" aria-label="Menu" aria-expanded={menu} aria-controls="menu" onclick={() => (menu = !menu)}><svg width="18" height="18" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true"><path d={menu ? 'M4 4l10 10M14 4L4 14' : 'M2.5 6h13M2.5 12h13'} /></svg></button>
    </div>
  </div>
</header>

<main id="top">
  <section class="hero">
    <div class="haze"><Dither /></div>
    <div class="wrap intro">
      <h1>See which app is slowing down your Mac</h1>
      <p class="lead">It lives in your notch. Free, open source and built in Rust.</p>
      <div class="cta"><a class="btn solid" href={REPO}>{@render gh()}Get the code</a><a class="btn over" href="#install">Build it</a></div>
    </div>
    <div class="wrap"><Mac /></div>
  </section>

  <section class="wrap split">
    <div>
      <h2>38 processes in.<br />One app out</h2>
      <p class="lead">Every background process counts toward the app that launched it.</p>
    </div>
    <Merge />
  </section>

  <section class="wrap" id="island">
    <h2>It hides in the notch until you need it</h2>
    <div class="states">
      <figure><img src={peek} alt="The notch widened to show the Insideout icon and a CPU figure" width="960" height="960" loading="lazy" /><figcaption>Hover to peek</figcaption></figure>
      <figure><img src={open} alt="The island open: six readings, a CPU chart, the four busiest apps and running dev servers" width="1440" height="960" loading="lazy" /><figcaption>Click to open</figcaption></figure>
    </div>
  </section>

  <section class="wrap" id="features">
    <h2>Go back to the moment it got slow</h2>
    <div class="shot"><img src={history} alt="The CPU page showing seven days of history, with the pointer on a spike and the busiest apps at that moment listed below" width="2240" height="1480" loading="lazy" /></div>
    <p class="cap">30 days of history, kept on your Mac</p>
    <div class="pair">
      <div><div class="shot"><img src={projects} alt="The Projects page: four project folders with their dev servers, ports and memory" width="1720" height="1120" loading="lazy" /></div><p class="cap">Dev servers, by project</p></div>
      <div><div class="shot"><img src={sensors} alt="The Sensors page: CPU and GPU temperature chart, named sensors and accessory batteries" width="1720" height="1120" loading="lazy" /></div><p class="cap">Temperatures and fans</p></div>
    </div>
    <ul class="more">{#each MORE as t}<li>{t}</li>{/each}</ul>
  </section>

  <section class="wrap" id="light">
    <h2>Built in Rust, so it stays out of the way</h2>
    <dl class="num">
      <div><dd>6.9<small>MB</small></dd><dt>App size</dt></div>
      <div><dd>0.7<small>%</small></dd><dt>Of one core, window closed</dt></div>
      <div><dd>145<small>MB</small></dd><dt>Memory, web view included</dt></div>
      <div><dd>0</dd><dt>Network requests</dt></div>
    </dl>
    <p class="note">Measured on a MacBook Air with M5, December 2026</p>
  </section>

  <section class="install" id="install">
    <div class="wrap split">
      <div>
        <h2>Build your own copy</h2>
        <p class="lead">There is no download, because I don’t have a paid Apple Developer license to sign one. Get the code, build it on your Mac, and it opens like any other app.</p>
        <p class="needs">Needs macOS 15, Apple silicon, <a href="https://rustup.rs">Rust</a>, <a href="https://nodejs.org">Node</a>, <a href="https://pnpm.io">pnpm</a> and Apple’s Command Line Tools</p>
      </div>
      <figure class="term">
        <figcaption>Terminal<button onclick={copy} aria-live="polite">{copied ? 'Copied' : 'Copy all'}</button></figcaption>
        <ol>{#each STEPS as [what, cmd]}<li><span>{what}</span><code>{cmd}</code></li>{/each}</ol>
      </figure>
    </div>
    <div class="close"><Dither from="below" /></div>
  </section>
</main>

<footer>
  <div class="wrap foot">
  <a class="brand" href="#top"><img src={icon} alt="" width="24" height="24" />Insideout</a>
  <p>Maintained by <a href="https://github.com/sarankumar1325">sarankumar1325</a> and <a href="https://github.com/swsarancodes">swsarancodes</a>. Not affiliated with Apple.</p>
  <a href="{REPO}/blob/main/LICENSE">MIT license</a>
  </div>
</footer>

<style>
  header { position: fixed; top: 0; left: 0; right: 0; z-index: 10; border-bottom: 1px solid transparent; transition: background-color 0.2s, border-color 0.2s; }
  header.solid { background: var(--bg); border-color: var(--line); }
  .bar { display: grid; grid-template-columns: 1fr auto 1fr; align-items: center; height: 64px; }
  .bar .brand { justify-self: start; }
  .end { justify-self: end; display: flex; align-items: center; gap: 8px; }
  .burger { display: none; place-items: center; width: 36px; height: 36px; border-radius: 9px; box-shadow: inset 0 0 0 1px var(--line-2); }
  .brand { display: flex; align-items: center; gap: 10px; font-weight: 560; letter-spacing: -0.012em; white-space: nowrap; }
  nav { display: flex; gap: 4px; font-size: 14px; color: var(--ink-2); }
  nav a { padding: 6px 14px; border-radius: 8px; }
  nav a[aria-current] { color: var(--ink); background: rgb(255 255 255 / 0.07); }
  nav a, footer a { transition: color 0.14s; }
  nav a:hover, footer a:hover { color: var(--ink); }

  .hero { position: relative; isolation: isolate; padding-top: 177px; overflow-x: clip; }
  .haze { position: absolute; z-index: -1; left: 0; right: 0; top: 0; height: 860px; }
  .intro { margin-bottom: 72px; }
  .intro h1 { max-width: 11em; }
  .intro .lead { margin-top: 24px; max-width: 30ch; color: var(--ink); }
  .cta { display: flex; flex-wrap: wrap; gap: 12px; margin-top: 32px; }
  .btn.over { background: rgb(8 9 10 / 0.6); }
  .btn.over:hover { background: rgb(30 32 37 / 0.8); }

  section { margin-bottom: 168px; }
  section > h2 { margin-bottom: 48px; }
  .split { display: grid; grid-template-columns: 5fr 7fr; gap: 72px; align-items: center; }
  .split .lead { margin-top: 20px; }

  .states { display: grid; grid-template-columns: 2fr 3fr; gap: 24px; }
  figure img { width: 100%; height: 440px; object-fit: cover; object-position: 50% 0; border-radius: 16px; }
  .states figcaption, .cap { margin-top: 16px; font-size: 15px; font-weight: 500; }

  .shot { border-radius: 14px; overflow: hidden; background: var(--panel); box-shadow: 0 0 0 1px var(--line-2); }
  .shot img { width: 100%; }
  .pair { display: grid; grid-template-columns: 1fr 1fr; gap: 24px; margin-top: 48px; }
  .more { display: grid; grid-template-columns: repeat(3, 1fr); column-gap: 24px; margin-top: 64px; border-bottom: 1px solid var(--line); }
  .more li { border-top: 1px solid var(--line); padding: 16px 0; color: var(--ink-2); }

  dl { display: grid; grid-template-columns: repeat(4, auto); justify-content: space-between; gap: 40px 24px; }
  dl div { display: flex; flex-direction: column; }
  dd { font-size: clamp(48px, 6vw, 80px); line-height: 1; font-weight: 500; letter-spacing: -0.045em; }
  small { font-size: 0.4em; color: var(--ink-3); letter-spacing: -0.01em; margin-left: 4px; }
  dt { margin-top: 12px; color: var(--ink-2); font-size: 15px; }
  .note { font-size: 13px; color: var(--ink-3); margin-top: 32px; }

  .install { position: relative; isolation: isolate; overflow: clip; margin-bottom: 0; padding-bottom: 240px; }
  .close { position: absolute; z-index: -1; left: 0; right: 0; bottom: 0; height: 300px; }
  .needs { margin-top: 20px; font-size: 14px; color: var(--ink-3); max-width: 44ch; }
  .needs a { color: var(--ink-2); text-decoration: underline; text-decoration-color: var(--line-2); text-underline-offset: 3px; }
  .term { border-radius: 16px; background: var(--panel); box-shadow: inset 0 0 0 1px var(--line-2); overflow: hidden; min-width: 0; }
  .term figcaption { display: flex; justify-content: space-between; align-items: center; height: 48px; padding: 0 24px; font-size: 13px; color: var(--ink-3); border-bottom: 1px solid var(--line); }
  .term button { color: var(--ink); font-weight: 500; padding: 8px 0; }
  .term ol { padding: 8px 24px 16px; counter-reset: step; }
  .term li { counter-increment: step; padding: 14px 0; }
  .term li + li { border-top: 1px solid var(--line); }
  .term span { display: block; font-size: 14px; font-weight: 500; }
  .term span::before { content: counter(step); display: inline-block; width: 20px; color: var(--ink-3); font-variant-numeric: tabular-nums; }
  .term code { display: block; margin: 4px 0 0 20px; font: 400 13px/1.7 ui-monospace, 'SF Mono', Menlo, monospace; color: var(--ink-2); overflow-wrap: anywhere; }

  footer { border-top: 1px solid var(--line); font-size: 14px; color: var(--ink-3); }
  .foot { display: flex; justify-content: space-between; align-items: center; gap: 24px; padding-top: 28px; padding-bottom: 28px; }
  footer .brand { color: var(--ink); }
  footer p a { color: var(--ink-2); }

  @media (max-width: 960px) {
    section { margin-bottom: 112px; }
    section > h2 { margin-bottom: 32px; }
    .hero { padding-top: 137px; }
    .intro { margin-bottom: 48px; }
    .split { grid-template-columns: minmax(0, 1fr); gap: 32px; }
    .states, .pair { grid-template-columns: minmax(0, 1fr); gap: 40px; }
    figure img { height: auto; aspect-ratio: 3 / 2; }
    dl { grid-template-columns: 1fr 1fr; justify-content: stretch; }
    .install { margin-bottom: 0; }
    .bar { grid-template-columns: 1fr auto; }
    .burger { display: grid; }
    nav { display: none; position: absolute; top: 100%; left: 0; right: 0; flex-direction: column; gap: 0; padding: 8px calc(var(--pad) - 14px) 16px; background: var(--bg); border-bottom: 1px solid var(--line); }
    nav.open { display: flex; }
    nav a { padding: 12px 14px; font-size: 16px; }
  }
  @media (max-width: 800px) { .foot { flex-direction: column; align-items: flex-start; gap: 16px; } .install { padding-bottom: 200px; } }
  @media (max-width: 640px) {
    .more { grid-template-columns: 1fr; }
    .term figcaption, .term ol { padding-left: 16px; padding-right: 16px; }
  }
</style>
