<script lang="ts">
  import { onMount } from 'svelte'
  // Slow haze drawn with an 8x8 Bayer matrix in five colours from the demo's wallpaper.
  // One canvas pixel covers CELL css pixels, so the dots are the texture and the GPU has little to do.
  let { from = 'behind' }: { from?: 'behind' | 'below' } = $props()
  const CELL = 3, FPS = 20
  let canvas: HTMLCanvasElement

  const FRAG = `
precision highp float;
uniform vec2 size; uniform float t; uniform float below; uniform vec3 ptr;
float hash(vec2 p){ p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p){ vec2 i = floor(p), f = fract(p); f = f*f*(3.-2.*f);
  return mix(mix(hash(i), hash(i+vec2(1,0)), f.x), mix(hash(i+vec2(0,1)), hash(i+vec2(1,1)), f.x), f.y); }
float fbm(vec2 p){ float v = 0., a = .5; for (int i = 0; i < 4; i++) { v += a*noise(p); p = mat2(1.6,1.2,-1.2,1.6)*p; a *= .5; } return v; }
float bayer2(vec2 a){ a = floor(a); return fract(a.x/2. + a.y*a.y*.75); }
float bayer4(vec2 a){ return bayer2(.5*a)*.25 + bayer2(a); }
float bayer8(vec2 a){ return bayer4(.5*a)*.25 + bayer2(a); }
vec3 ramp(float i){
  if (i < .5) return vec3(.031,.035,.039);
  if (i < 1.5) return vec3(.098,.133,.235);
  if (i < 2.5) return vec3(.275,.365,.580);
  if (i < 3.5) return vec3(.612,.541,.729);
  return vec3(.953,.804,.659);
}
void main(){
  vec2 px = gl_FragCoord.xy, uv = px / size;
  vec2 p = px / 170.;
  vec2 q = vec2(fbm(p + vec2(0., -t*.06)), fbm(p + vec2(5.2, 1.3 - t*.05)));
  float n = fbm(p*vec2(1., .8) + 2.2*q + vec2(t*.02, -t*.07));
  float m;
  if (below > .5) m = pow(1. - uv.y, 1.1) * 1.4;
  else {
    // Rises from the top edge of the Mac, highest on the right where there is no text.
    float wide = smoothstep(700./3., 1100./3., size.x);
    float h = max(uv.y - mix(.44, .32, wide), 0.) / .68;
    float fade = mix(4.5, mix(6., 1.15, smoothstep(.3, .86, uv.x)), wide);
    m = 1.4 * exp(-h * fade) * smoothstep(0., .22, uv.y) * smoothstep(.95, .6, uv.y);
  }
  vec2 k = (px - ptr.xy) / 60.;
  float v = smoothstep(.27, .6, n) * m + ptr.z * .22 * exp(-dot(k, k));
  gl_FragColor = vec4(ramp(clamp(floor(v*4.2 + bayer8(px)), 0., 4.)), 1.);
}`

  onMount(() => {
    const gl = canvas.getContext('webgl', { antialias: false, alpha: false, powerPreference: 'low-power' })
    if (!gl) return
    const prog = gl.createProgram()!
    for (const [kind, src] of [[gl.VERTEX_SHADER, 'attribute vec2 a; void main(){ gl_Position = vec4(a, 0., 1.); }'], [gl.FRAGMENT_SHADER, FRAG]] as const) {
      const s = gl.createShader(kind)!
      gl.shaderSource(s, src)
      gl.compileShader(s)
      gl.attachShader(prog, s)
    }
    gl.linkProgram(prog)
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return console.error(gl.getProgramInfoLog(prog))
    gl.useProgram(prog)
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer())
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW)
    gl.enableVertexAttribArray(0)
    gl.vertexAttribPointer(gl.getAttribLocation(prog, 'a'), 2, gl.FLOAT, false, 0, 0)
    const u = (n: string) => gl.getUniformLocation(prog, n)
    const uSize = u('size'), uT = u('t'), uBelow = u('below'), uPtr = u('ptr')
    const still = matchMedia('(prefers-reduced-motion: reduce)')
    let raf = 0, last = 0, seen = false, time = 40, warm = 0, over = false, x = 0, y = 0

    const draw = () => {
      gl.uniform2f(uSize, canvas.width, canvas.height)
      gl.uniform1f(uT, time)
      gl.uniform1f(uBelow, from === 'below' ? 1 : 0)
      gl.uniform3f(uPtr, x, y, warm)
      gl.drawArrays(gl.TRIANGLES, 0, 3)
    }
    const step = (now: number) => {
      raf = requestAnimationFrame(step)
      if (now - last < 1000 / FPS) return
      time += Math.min(now - last, 100) / 1000
      last = now
      warm += ((over ? 1 : 0) - warm) * 0.12
      draw()
    }
    // Nothing runs while it is off screen, in a hidden tab, or when motion is reduced.
    const sync = () => {
      cancelAnimationFrame(raf)
      if (seen && !document.hidden && !still.matches) raf = requestAnimationFrame(step)
    }
    const fit = new ResizeObserver(() => {
      canvas.width = Math.ceil(canvas.clientWidth / CELL)
      canvas.height = Math.ceil(canvas.clientHeight / CELL)
      gl.viewport(0, 0, canvas.width, canvas.height)
      draw()
    })
    const watch = new IntersectionObserver(([e]) => { seen = e.isIntersecting; sync() })
    const move = (e: PointerEvent) => {
      const r = canvas.getBoundingClientRect()
      over = e.pointerType === 'mouse' && e.clientY > r.top && e.clientY < r.bottom
      if (over) { x = (e.clientX - r.left) / CELL; y = (r.bottom - e.clientY) / CELL }
    }
    fit.observe(canvas)
    watch.observe(canvas)
    addEventListener('pointermove', move, { passive: true })
    document.addEventListener('visibilitychange', sync)
    still.addEventListener('change', sync)
    return () => {
      cancelAnimationFrame(raf)
      fit.disconnect()
      watch.disconnect()
      removeEventListener('pointermove', move)
      document.removeEventListener('visibilitychange', sync)
      still.removeEventListener('change', sync)
    }
  })
</script>

<canvas bind:this={canvas} aria-hidden="true"></canvas>

<style>
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; image-rendering: pixelated; pointer-events: none; }
</style>
