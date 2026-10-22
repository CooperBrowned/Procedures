import { defineConfig } from 'vitest/config';

// API integration suite against a real local Worker (wrangler dev). `npm run test:integration`.
export default defineConfig({
  test: {
    root: import.meta.dirname,
    include: ['**/*.test.ts'],
    globalSetup: ['./setup.ts'],
    fileParallelism: false,
    testTimeout: 60_000,
    hookTimeout: 240_000,
  },
});
