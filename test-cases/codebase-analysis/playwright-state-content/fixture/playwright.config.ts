import { defineConfig } from '@playwright/test'
import { browserOptions, defaults } from '@example/browser-settings'

function createConfig(options) {
  return browserOptions({
    ...options,
    use: { storageState: { cookies: [], origins: [{ origin: 'https://example.org', localStorage: [] }] } },
  })
}
export default defineConfig(createConfig({ testDir: 'e2e', use: { ...defaults } }))
