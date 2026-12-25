// Builds the app's own interface with sample data, for the live demo on the website.
import { defineConfig } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'

process.env.VITE_DEMO = '1'
export default defineConfig({
  plugins: [svelte()],
  base: './',
  build: {
    target: 'safari18',
    outDir: 'site/public/demo',
    emptyOutDir: true,
    rollupOptions: { input: { main: 'index.html', notch: 'notch.html' } },
  },
})
