import { defineConfig } from '@playwright/test';

export default defineConfig({
  name: 'config-b',
  testDir: './spec',
  projects: [{ name: 'mobile' }],
});
