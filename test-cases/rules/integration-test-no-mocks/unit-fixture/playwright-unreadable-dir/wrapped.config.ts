import { defineConfig } from '@playwright/test';

const config = {
  projects: [{ name: 'desktop', testDir: process.env.E2E_DIR, testMatch: /never/ }],
};
export default defineConfig(config);
