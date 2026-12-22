import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
export default defineConfig(({ mode }) => ({
  plugins: [svelte()],
  base: './',
  publicDir: mode === 'production' ? false : 'demo-midia',
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  define: { __DEMO__: JSON.stringify(mode !== 'production') },
  build: { target: 'chrome110', outDir: mode === 'demo' ? 'demo' : 'dist', emptyOutDir: true, chunkSizeWarningLimit: 2000 },
}));
