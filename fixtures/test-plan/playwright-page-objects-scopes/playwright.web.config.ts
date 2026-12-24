import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './e2e/web',
  use: { baseURL: 'http://localhost:3000' },
});
