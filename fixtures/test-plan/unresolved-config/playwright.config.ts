import { defineConfig } from '@playwright/test'

function readMatchers() {
  return ['**/*.spec.ts']
}

export default defineConfig({
  projects: [
    { name: 'browser', testDir: './browser', testMatch: readMatchers() },
    { name: 'safe', testDir: './safe', testMatch: '**/*.spec.ts' },
  ],
})
