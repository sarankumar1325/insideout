import { defineConfig } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 5199, strictPort: true, watch: { ignored: ['**/src-tauri/**'] } },
  build: {
    target: 'safari18',
    rollupOptions: { input: { main: 'index.html', notch: 'notch.html' } },
  },
})
