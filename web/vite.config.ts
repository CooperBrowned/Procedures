import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { VitePWA } from 'vite-plugin-pwa';

// `npm run dev` serves the UI with HMR and proxies API/auth to `wrangler dev` on :8787.
// For sign-in to work through the proxy, set APP_ORIGIN=http://localhost:5173 in .dev.vars.
export default defineConfig({
  plugins: [
    svelte(),
    VitePWA({
      // OFF-01: app shell precached so the installed app launches with no network.
      // A new version waits until the user taps Reload (lib/pwa.svelte.ts), so an update never
      // swaps the app out from under someone mid-run. Registration is bundled into the app's own
      // JS, which keeps the CSP free of inline scripts (SEC-03).
      registerType: 'prompt',
      injectRegister: false,
      // Our own service worker (src/sw.ts): precache + offline photo serving from IndexedDB.
      strategies: 'injectManifest',
      srcDir: 'src',
      filename: 'sw.ts',
      injectManifest: {
        globPatterns: ['**/*.{js,css,html,svg,png,woff2,wasm}'],
        maximumFileSizeToCacheInBytes: 4 * 1024 * 1024,
      },
      includeAssets: ['icons/*.png', 'icons/icon.svg'],
      manifest: {
        name: 'Procedures',
        short_name: 'Procedures',
        description: 'Write step-by-step procedures and run them with your team, online or offline.',
        start_url: '/',
        scope: '/',
        display: 'standalone',
        background_color: '#ffffff',
        theme_color: '#f5f5f7',
        icons: [
          { src: '/icons/icon-192.png', sizes: '192x192', type: 'image/png', purpose: 'any' },
          { src: '/icons/icon-512.png', sizes: '512x512', type: 'image/png', purpose: 'any' },
          // Logo inside Android's safe zone, for launchers that crop icons to circles or squircles.
          { src: '/icons/maskable-512.png', sizes: '512x512', type: 'image/png', purpose: 'maskable' },
        ],
      },
    }),
  ],
  server: {
    proxy: {
      '/api': 'http://localhost:8787',
      '/auth': 'http://localhost:8787',
    },
  },
  build: {
    target: 'es2022',
  },
});
