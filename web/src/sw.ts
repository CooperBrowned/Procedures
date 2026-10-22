/// <reference lib="webworker" />
// OFF-01/02/07: the app shell is precached so the installed app starts with no network; photos
// are cached once seen (they never change: content-addressed, IMG-06); photos taken offline are
// served from IndexedDB until they've been uploaded.

import { ExpirationPlugin } from 'workbox-expiration';
import { cleanupOutdatedCaches, createHandlerBoundToURL, precacheAndRoute } from 'workbox-precaching';
import { NavigationRoute, registerRoute } from 'workbox-routing';
import { CacheFirst } from 'workbox-strategies';
import { openStore } from './lib/offline/db';

declare const self: ServiceWorkerGlobalScope;

precacheAndRoute(self.__WB_MANIFEST);
cleanupOutdatedCaches();

// Every app URL (/p/…, /r/…) loads the shell; the API and sign-in always go to the network.
registerRoute(new NavigationRoute(createHandlerBoundToURL('/index.html'), { denylist: [/^\/api\//, /^\/auth\//] }));

const images = new CacheFirst({
  cacheName: 'images',
  plugins: [new ExpirationPlugin({ maxEntries: 4000, purgeOnQuotaError: true })],
});

registerRoute(
  ({ url, request }) => request.method === 'GET' && /^\/api\/images\/sha256:[0-9a-f]{64}$/.test(decodeURIComponent(url.pathname)),
  async (options) => {
    const sha = decodeURIComponent(options.url.pathname).split('/').pop()!;
    try {
      const pending = await (await openStore()).get('blobs', sha);
      if (pending) return new Response(pending.blob, { headers: { 'Content-Type': pending.blob.type || 'image/jpeg' } });
    } catch {
      // IndexedDB unavailable: fall through to the cache and network.
    }
    return images.handle(options);
  },
);

// The app asks a waiting update to take over when the user taps Reload (lib/pwa.svelte.ts).
self.addEventListener('message', (event) => {
  if (event.data?.type === 'SKIP_WAITING') self.skipWaiting();
});
