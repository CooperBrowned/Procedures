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
      registerType: 'autoUpdate',
      injectRegister: 'script', // external file, keeps CSP free of inline scripts (SEC-03)
      includeAssets: ['icons/*.png', 'icons/icon.svg'],
      manifest: {
        name: 'Procedures',
        short_name: 'Procedures',
        description: 'Write procedures and run them, online or offline.',
        start_url: '/',
        scope: '/',
        display: 'standalone',
        background_color: '#0f172a',
        theme_color: '#0f172a',
        icons: [
          { src: '/icons/icon-192.png', sizes: '192x192', type: 'image/png' },
          { src: '/icons/icon-512.png', sizes: '512x512', type: 'image/png' },
          { src: '/icons/icon-512.png', sizes: '512x512', type: 'image/png', purpose: 'maskable' },
        ],
      },
      workbox: {
        navigateFallback: '/index.html',
        // API and auth must always reach the network; offline data comes from IndexedDB (M7).
        navigateFallbackDenylist: [/^\/api\//, /^\/auth\//],
        globPatterns: ['**/*.{js,css,html,svg,png,woff2}'],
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
