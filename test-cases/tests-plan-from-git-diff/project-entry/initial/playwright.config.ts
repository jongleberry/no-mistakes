import { defineConfig, devices } from '@playwright/test'
// Shared across Chromium runs.
const timeout = 1000
// Browser settings
export default defineConfig({
  testDir: './tests',
  use: { locale: 'en' },
  webServer: { command: 'serve', port: 3000 },
  globalSetup: './setup.ts',
  projects: [
    { name: 'setup', testMatch: '**/*.setup.ts', workers: 2 },
    { name: 'chromium', dependencies: ['setup'], timeout },
    { name: 'firefox', use: devices['Desktop Firefox'] },
  ],
})
