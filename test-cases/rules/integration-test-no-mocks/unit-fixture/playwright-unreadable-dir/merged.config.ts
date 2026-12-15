import { defineConfig } from '@playwright/test';

export default defineConfig(
  { projects: [{ name: 'desktop', testDir: process.env.E2E_DIR, testMatch: /never/ }] },
  { projects: [{ name: 'desktop', testMatch: /users[.]spec[.]ts$/ }] },
);
