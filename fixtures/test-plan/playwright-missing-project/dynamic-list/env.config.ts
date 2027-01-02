import { defineConfig } from '@playwright/test';
export default defineConfig({
  testDir: './spec',
  projects: process.env.CI ? [{ name: 'desktop' }] : [{ name: 'mobile' }],
});
