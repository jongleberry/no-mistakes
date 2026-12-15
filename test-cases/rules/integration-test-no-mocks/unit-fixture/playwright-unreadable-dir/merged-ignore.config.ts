import { defineConfig } from '@playwright/test';

export default defineConfig(
  { name: 'desktop', testDir: process.env.E2E_DIR, testIgnore: /users[.]spec[.]ts$/ },
  { testIgnore: /other[.]spec[.]ts$/ },
);
