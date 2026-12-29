import { defineConfig } from '@playwright/test'

export default defineConfig({
  testDir: './specs',
  projects: [
    { name: 'cutting', testMatch: /\.cut\.ts$/ },
    { name: 'folding' },
  ],
})
