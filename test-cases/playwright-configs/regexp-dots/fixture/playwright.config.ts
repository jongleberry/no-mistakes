import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './tests',
  projects: [{ name: 'browser', testMatch: /browser\/.*.test.ts/ }],
});
