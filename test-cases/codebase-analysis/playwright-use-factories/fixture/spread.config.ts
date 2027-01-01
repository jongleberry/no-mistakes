import { defineConfig } from '@playwright/test'
function getUseOptions() { return { storageState: { cookies: [], origins: [] } } }
export default defineConfig({ testDir: 'e2e', use: { ...getUseOptions(), headless: true } })
