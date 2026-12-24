import { defineConfig } from '@playwright/test';

export default defineConfig({
  use: { baseURL: 'http://localhost:3000' },
  projects: [
    { name: 'web', testDir: './e2e/web' },
    { name: 'admin', testDir: './e2e/admin' },
  ],
});
