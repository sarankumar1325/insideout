<script lang="ts">
  import { REPO } from './links'
  import icon from './assets/icon.webp'
  import peek from './assets/peek.webp'
  import open from './assets/open.webp'
  import history from './assets/history.webp'
  import projects from './assets/projects.webp'
  import sensors from './assets/sensors.webp'
  import Mac from './lib/Mac.svelte'
  import Merge from './lib/Merge.svelte'

  const STEPS = ['git clone https://github.com/sarankumar1325/insideout', 'cd insideout && pnpm install', 'pnpm app', 'open src-tauri/target/release/bundle/macos/Insideout.app']
  let copied = $state(false)
  async function copy() {
    await navigator.clipboard.writeText(STEPS.join('\n'))
    copied = true
    setTimeout(() => (copied = false), 1800)
  }
  const MORE = [
    ['Find any process', 'Search by name or process ID and get the app it belongs to', '⌘F'],
    ['Energy in watts', 'What each app draws, with battery health and cycles', '⌘7'],
    ['Volume for each app', 'A separate slider for everything playing. New, still being tested', '⌘9'],
    ['Alerts with a culprit', 'Told which app is behind high CPU, growing memory or heavy disk writes', ''],
    ['Quit, restart or pause', 'Stop an app or one process, after a confirmation', ''],
    ['Share card', 'Your readings as an image, without app names', '⌘E'],
  ]
</script>

{#snippet gh()}<svg width="18" height="18" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true"><path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82a7.6 7.6 0 0 1 4 0c1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8 8 0 0 0 16 8c0-4.42-3.58-8-8-8"/></svg>{/snippet}

<header>
  <div class="wrap bar">
    <a class="brand" href="#top"><img src={icon} alt="" width="28" height="28" />Insideout</a>
    <nav aria-label="Main"><a href="#island">Island</a><a href="#features">Features</a><a href="#light">Built in Rust</a><a href="#install">Install</a></nav>
    <a class="btn small" href={REPO}>{@render gh()}GitHub</a>
  </div>
</header>

<main id="top">
  <section class="hero">
    <div class="wrap intro">
      <h1>See which app is slowing down your Mac</h1>
      <div>
        <p class="lead">A free, open source monitor that lives in your notch. It counts every background process toward the app that launched it, and it is small and quick because it is written in Rust.</p>
        <div class="cta"><a class="btn solid" href={REPO}>{@render gh()}Get it on GitHub</a><a class="btn" href="#install">How to install</a></div>
      </div>
    </div>
    <div class="wrap"><Mac /></div>
  </section>

  <section class="wrap split">
    <div>
      <h2>Your browser is 38 processes. See it as one</h2>
      <p class="lead">Open a few tabs and the browser starts a process for each. Listed one by one they all look harmless. Insideout follows each process back to its app and gives you the sum, for CPU, memory, disk, network, GPU and energy.</p>
      <p class="lead">Every process is still there when you open the app’s row.</p>
    </div>
    <Merge />
  </section>

  <section class="wrap" id="island">
    <div class="head">
      <h2>It hides in the notch until you need it</h2>
      <p class="lead">At rest the island is exactly the size of the camera housing, so you see nothing extra. Opening it does not take focus from the app you are typing in.</p>
    </div>
    <div class="states">
      <figure class="tall"><img src={open} alt="The island open: six readings, a CPU chart, the four busiest apps and running dev servers" width="1440" height="960" loading="lazy" /><figcaption><h3>Click to open</h3><p>Six readings, the busiest apps for each, and your dev servers with their ports. Click away and it folds back</p></figcaption></figure>
      <figure><img src={peek} alt="The notch widened to show the Insideout icon and CPU at 34%" width="960" height="960" loading="lazy" /><figcaption><h3>Hover to peek</h3><p>The notch widens just enough for the icon and the CPU figure</p></figcaption></figure>
    </div>
  </section>

  <section class="wrap" id="features">
    <div class="head">
      <h2>Go back to the moment it got slow</h2>
      <p class="lead">Insideout keeps 30 days of readings in a small database on your Mac. Move along the chart and the list below shows what was running hardest at that minute.</p>
    </div>
    <div class="shot"><img src={history} alt="The CPU page showing seven days of history, with the pointer on a spike and the busiest apps at that moment listed below" width="2240" height="1480" loading="lazy" /></div>
    <div class="pair">
      <div><div class="shot"><img src={projects} alt="The Projects page: four project folders with their dev servers, ports and memory" width="1720" height="1120" loading="lazy" /></div><h3>Every dev server, by project</h3><p>See the port and memory each folder is using, and which servers have gone quiet. Stop one, or just the idle ones</p></div>
      <div><div class="shot"><img src={sensors} alt="The Sensors page: CPU and GPU temperature chart, named sensors and accessory batteries" width="1720" height="1120" loading="lazy" /></div><h3>Heat, fans and batteries</h3><p>Sensors are labelled by part, like CPU, GPU and storage. Headphones and mice show the charge they have left</p></div>
    </div>
    <ul class="more">{#each MORE as [t, d, k]}<li><h3>{t}</h3><p>{d}</p>{#if k}<kbd>{k}</kbd>{/if}</li>{/each}</ul>
  </section>

  <section class="wrap split" id="light">
    <div>
      <h2>Built in Rust, so it stays out of the way</h2>
      <p class="lead">The sampler is Rust and takes most readings straight from the macOS kernel. It slows down when nothing is on screen. The interface uses the web view already in macOS, so no browser is bundled.</p>
      <dl class="num">
        <div><dt>App size</dt><dd>6.9 MB</dd></div>
        <div><dt>CPU with the window closed</dt><dd>0.7% <small>of one core</small></dd></div>
        <div><dt>Memory, web view included</dt><dd>145 MB</dd></div>
        <div><dt>Requests to the internet</dt><dd>None</dd></div>
      </dl>
      <p class="note">Measured on a MacBook Air with M5 in December 2026</p>
    </div>
    <figure class="code">
      <figcaption>src-tauri/src/engine.rs</figcaption>
<pre><code><b>const</b> VISIBLE_EVERY: <u>Duration</u> = <u>Duration</u>::from_secs(<s>2</s>);
<b>const</b> HIDDEN_EVERY: <u>Duration</u> = <u>Duration</u>::from_secs(<s>10</s>);

<i>// a window that is not showing is not sent</i>
<i>// anything, so it does not redraw</i>
<b>if</b> main_visible(&amp;app, &amp;core) {'{'}
    <b>let</b> _ = app.emit_to(<em>"main"</em>, <em>"snapshot"</em>, &amp;sample.snapshot);
{'}'}
<b>if</b> notch_open {'{'}
    <b>let</b> _ = app.emit_to(<em>"notch"</em>, <em>"snapshot"</em>, &amp;sample.snapshot);
{'}'}</code></pre>
    </figure>
  </section>

  <section class="wrap split" id="install">
    <div>
      <h2>Free, open source, yours to change</h2>
      <p class="lead">Insideout is under the MIT license. Use it, read it, fork it, send a pull request. There is no account, no license key and no analytics.</p>
      <p class="lead">You need a Mac with Apple silicon on macOS 15 or later, plus Rust, Node, pnpm and Apple’s Command Line Tools. The first build takes a few minutes.</p>
      <div class="cta"><a class="btn solid" href={REPO}>{@render gh()}Get it on GitHub</a><a class="btn" href="{REPO}/issues">Report a problem</a></div>
    </div>
    <figure class="code term">
      <figcaption>Terminal<button onclick={copy}>{copied ? 'Copied' : 'Copy'}</button></figcaption>
      <ol>{#each STEPS as s}<li><code>{s}</code></li>{/each}</ol>
    </figure>
  </section>
</main>

<footer class="wrap">
  <a class="brand" href="#top"><img src={icon} alt="" width="24" height="24" />Insideout</a>
  <p>Maintained by <a href="https://github.com/sarankumar1325">sarankumar1325</a> and <a href="https://github.com/swsarancodes">swsarancodes</a>. Not affiliated with Apple.</p>
  <a href="{REPO}/blob/main/LICENSE">MIT license</a>
</footer>

<style>
  header { position: sticky; top: 0; z-index: 10; background: rgb(8 9 10 / 0.82); backdrop-filter: blur(16px); -webkit-backdrop-filter: blur(16px); border-bottom: 1px solid var(--line); }
  .bar { display: flex; align-items: center; justify-content: space-between; height: 64px; }
  .brand { display: flex; align-items: center; gap: 10px; font-weight: 560; letter-spacing: -0.012em; }
  nav { display: flex; gap: 32px; font-size: 14px; color: var(--ink-2); }
  nav a, footer a { transition: color 0.14s; }
  nav a:hover, footer a:hover { color: var(--ink); }

  .hero { padding-top: 88px; overflow-x: clip; }
  .intro { display: grid; grid-template-columns: 1.45fr 1fr; gap: 32px 72px; align-items: end; margin-bottom: 64px; }
  .cta { display: flex; flex-wrap: wrap; gap: 12px; margin-top: 28px; }

  section { margin-bottom: 168px; }
  .split { display: grid; grid-template-columns: 5fr 7fr; gap: 72px; align-items: center; }
  .split .lead { margin-top: 20px; }
  .head { display: grid; grid-template-columns: 1.2fr 1fr; gap: 24px 72px; align-items: end; margin-bottom: 48px; }

  .states { display: grid; grid-template-columns: 3fr 2fr; gap: 24px; }
  figure img { width: 100%; height: 440px; object-fit: cover; object-position: 50% 0; border-radius: 16px; }
  figcaption h3 { margin-top: 20px; }
  figcaption p, .pair p, .more p { color: var(--ink-3); font-size: 15px; margin-top: 4px; max-width: 52ch; }

  .shot { border-radius: 14px; overflow: hidden; background: var(--panel); box-shadow: 0 0 0 1px var(--line-2); }
  .shot img { width: 100%; }
  .pair { display: grid; grid-template-columns: 1fr 1fr; gap: 24px; margin-top: 24px; }
  .pair h3 { margin-top: 20px; }
  .more { display: grid; grid-template-columns: repeat(3, 1fr); column-gap: 24px; margin-top: 72px; }
  .more li { position: relative; border-top: 1px solid var(--line); padding: 20px 48px 28px 0; }
  kbd { position: absolute; top: 20px; right: 0; display: grid; place-items: center; height: 24px; min-width: 32px; padding: 0 6px; border-radius: 6px; box-shadow: inset 0 0 0 1px var(--line-2); font: 500 12px 'Inter Variable', sans-serif; color: var(--ink-3); }

  dl { margin-top: 32px; }
  dl div { display: flex; justify-content: space-between; align-items: baseline; gap: 16px; padding: 14px 0; border-top: 1px solid var(--line); }
  dt { color: var(--ink-2); }
  dd { font-size: 20px; font-weight: 520; letter-spacing: -0.015em; white-space: nowrap; }
  small { font-size: 14px; font-weight: 400; color: var(--ink-3); letter-spacing: 0; }
  .note { font-size: 13px; color: var(--ink-3); margin-top: 8px; }

  .code { border-radius: 16px; background: var(--panel); box-shadow: inset 0 0 0 1px var(--line); overflow: hidden; min-width: 0; }
  .code figcaption { display: flex; justify-content: space-between; align-items: center; height: 48px; padding: 0 24px; font-size: 13px; color: var(--ink-3); border-bottom: 1px solid var(--line); }
  .code figcaption button { color: var(--ink-2); font-weight: 500; }
  .code figcaption button:hover { color: var(--ink); }
  pre, .term ol { margin: 0; padding: 24px; overflow-x: auto; font: 400 13.5px/1.85 ui-monospace, 'SF Mono', Menlo, monospace; color: #c9ccd4; }
  code { font: inherit; }
  pre b { font-weight: 400; color: #a5adf5; } pre u { text-decoration: none; color: #7fc8bd; } pre s { text-decoration: none; color: #e9a27c; } pre em { font-style: normal; color: #d9b36a; } pre i { font-style: normal; color: #7b808a; }
  .term li { white-space: nowrap; }
  .term li::before { content: '$'; margin-right: 12px; color: #7b808a; }

  footer { display: flex; justify-content: space-between; align-items: center; gap: 24px; padding-top: 32px; padding-bottom: 48px; font-size: 14px; color: var(--ink-3); position: relative; }
  footer::before { content: ''; position: absolute; top: 0; left: var(--pad); right: var(--pad); height: 1px; background: var(--line); }
  footer .brand { color: var(--ink); }
  footer p a { color: var(--ink-2); }

  @media (max-width: 960px) {
    section { margin-bottom: 112px; }
    .hero { padding-top: 56px; }
    .intro, .split, .head { grid-template-columns: minmax(0, 1fr); gap: 24px; }
    .intro { margin-bottom: 40px; }
    .split { gap: 40px; }
    .states, .pair { grid-template-columns: minmax(0, 1fr); gap: 40px; }
    figure img { height: auto; aspect-ratio: 3 / 2; }
    .more { grid-template-columns: 1fr 1fr; margin-top: 48px; }
    nav { display: none; }
  }
  @media (max-width: 640px) {
    .more { grid-template-columns: 1fr; }
    footer { flex-direction: column; align-items: flex-start; }
    pre { font-size: 12px; }
  }
</style>
