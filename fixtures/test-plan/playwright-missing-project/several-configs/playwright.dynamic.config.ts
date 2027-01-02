import { defineConfig } from '@playwright/test';

export default defineConfig({
  name: 'config-dynamic',
  testDir: './spec',
  projects: process.env.CI ? [{ name: 'desktop' }] : [{ name: 'tablet' }],
});
