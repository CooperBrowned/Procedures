import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vitest/config';

// API integration suite against a real local Worker (wrangler dev). `npm run test:integration`.
export default defineConfig({
  resolve: {
    // One copy of Yjs: the tests and the web code they import must share it.
    alias: { yjs: fileURLToPath(new URL('../web/node_modules/yjs/dist/yjs.mjs', import.meta.url)) },
  },
  test: {
    root: import.meta.dirname,
    include: ['**/*.test.ts'],
    globalSetup: ['./setup.ts'],
    fileParallelism: false,
    testTimeout: 60_000,
    hookTimeout: 240_000,
  },
});
