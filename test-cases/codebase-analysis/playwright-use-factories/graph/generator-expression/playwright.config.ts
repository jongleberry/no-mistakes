import { defineConfig } from '@playwright/test'
const getUseOptions = function* () {
  return { storageState: 'session.data' }
}
export default defineConfig({ testDir: 'e2e', use: getUseOptions() })
