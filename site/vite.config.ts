import { defineConfig } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'

// Relative paths, so the page works at /insideout/ and at the root of a custom domain.
export default defineConfig({ plugins: [svelte()], base: './', server: { port: 5200, strictPort: true } })
