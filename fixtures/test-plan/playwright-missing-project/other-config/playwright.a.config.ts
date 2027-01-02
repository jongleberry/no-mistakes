import { defineConfig } from '@playwright/test';

export default defineConfig({
  name: 'config-a',
  testDir: './spec',
  projects: [{ name: 'desktop' }],
});
