<script lang="ts" module>
  // 16px grid, 1.4 stroke. One hand, one weight.
  const P = {
    overview: '<rect x="2.5" y="2.5" width="4.5" height="6" rx="1"/><rect x="9" y="7.5" width="4.5" height="6" rx="1"/><path d="M9 3.5a1 1 0 0 1 1-1h2.5a1 1 0 0 1 1 1V5h-4.5zM2.5 11H7v1.5a1 1 0 0 1-1 1H3.5a1 1 0 0 1-1-1z"/>',
    cpu: '<rect x="4" y="4" width="8" height="8" rx="1.5"/><path d="M6.5 1.75V4M9.5 1.75V4M6.5 12v2.25M9.5 12v2.25M1.75 6.5H4M1.75 9.5H4M12 6.5h2.25M12 9.5h2.25"/>',
    memory: '<path d="M2 5.5a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v5H2zM2 10.5v1.75M5 10.5v1.75M8 10.5v1.75M11 10.5v1.75M14 10.5v1.75M5 7v1.25M8 7v1.25M11 7v1.25"/>',
    disk: '<path d="M2.5 9 4 3.8a1 1 0 0 1 1-.8h6a1 1 0 0 1 1 .8L13.5 9"/><rect x="2.5" y="9" width="11" height="4" rx="1"/><path d="M11 11h.01"/>',
    network: '<path d="M5 13V3M2.5 5.5 5 3l2.5 2.5M11 3v10M8.5 10.5 11 13l2.5-2.5"/>',
    gpu: '<path d="m8 1.75 5.5 3.1v6.3L8 14.25l-5.5-3.1v-6.3zM8 8l5.5-3.1M8 8v6.2M8 8 2.5 4.9"/>',
    energy: '<path d="M9 1.75 3.25 9H8l-1 5.25L12.75 7H8z"/>',
    temperature: '<path d="M6.25 9V3.5a1.75 1.75 0 0 1 3.5 0V9a3 3 0 1 1-3.5 0zM8 6v5"/>',
    sensors: '<path d="M6.25 9V3.5a1.75 1.75 0 0 1 3.5 0V9a3 3 0 1 1-3.5 0zM8 6v5"/>',
    sound: '<path d="M2.5 6.25h2L8 3.25v9.5l-3.5-3h-2zM10.5 6a3 3 0 0 1 0 4M12.25 4a5.7 5.7 0 0 1 0 8"/>',
    muted: '<path d="M2.5 6.25h2L8 3.25v9.5l-3.5-3h-2zM10.75 6.5l3 3M13.75 6.5l-3 3"/>',
    projects: '<path d="m4.75 5-3 3 3 3M11.25 5l3 3-3 3M9.25 3 6.75 13"/>',
    settings: '<path d="M2 5h6.25M12.25 5H14M2 11h1.75M7.75 11H14"/><circle cx="10.25" cy="5" r="1.9"/><circle cx="5.75" cy="11" r="1.9"/>',
    search: '<circle cx="7" cy="7" r="4.5"/><path d="m10.5 10.5 3.25 3.25"/>',
    share: '<path d="M8 10V2M5 4.75 8 1.75l3 3M3 8.5v4a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1v-4"/>',
    chevron: '<path d="m6 3.75 4.25 4.25L6 12.25"/>',
    more: '<path d="M3.5 8h.01M8 8h.01M12.5 8h.01" stroke-width="2"/>',
    window: '<path d="M9.5 2.5h4v4M13.25 2.75 8.5 7.5M6.5 3.5H3.5a1 1 0 0 0-1 1v8a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1v-3"/>',
    check: '<path d="m3 8.5 3.25 3.25L13 4.75"/>',
    warn: '<path d="M8 2.25 14.25 13H1.75zM8 6.5V9.5M8 11.25h.01"/>',
    x: '<path d="m4 4 8 8M12 4l-8 8"/>',
    pause: '<path d="M5.75 3.5v9M10.25 3.5v9"/>',
    down: '<path d="M8 3v10M4 9l4 4 4-4"/>',
    up: '<path d="M8 13V3M4 7l4-4 4 4"/>',
    headphones: '<path d="M2.5 10.5V8a5.5 5.5 0 0 1 11 0v2.5"/><rect x="2.5" y="9" width="2.75" height="4.25" rx="1"/><rect x="10.75" y="9" width="2.75" height="4.25" rx="1"/>',
    mouse: '<rect x="4.25" y="1.75" width="7.5" height="12.5" rx="3.75"/><path d="M8 4.25v2"/>',
    keyboard: '<rect x="1.75" y="4" width="12.5" height="8" rx="1.5"/><path d="M4.5 6.75h.01M7 6.75h.01M9.5 6.75h.01M11.5 6.75h.01M5.5 9.5h5"/>',
    trackpad: '<rect x="2" y="3" width="12" height="10" rx="1.5"/><path d="M2 10h12M8 10v3"/>',
    other: '<circle cx="8" cy="8" r="5.5"/>',
    logo: '<path d="M8.25 3.25H4.5a2 2 0 0 0-2 2v6.25a2 2 0 0 0 2 2h6.25a2 2 0 0 0 2-2V7.75" stroke-width="1.7"/><rect x="9.25" y="1.75" width="5" height="5" rx="1.5" fill="currentColor" stroke="none"/>',
  } as const
  export type IconName = keyof typeof P
</script>
<script lang="ts">
  let { name, size = 16 }: { name: IconName; size?: number } = $props()
</script>
<svg width={size} height={size} viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{@html P[name]}</svg>
<style>svg { display: block; flex: none; }</style>
