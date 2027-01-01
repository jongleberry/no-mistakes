import { defineConfig } from '@playwright/test'
async function getUseOptions() {
  return { storageState: 'session.data' }
}
export default defineConfig({ testDir: 'e2e', use: getUseOptions() })
