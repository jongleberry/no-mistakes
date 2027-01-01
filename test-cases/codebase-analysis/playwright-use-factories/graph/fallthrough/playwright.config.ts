import { defineConfig } from '@playwright/test'
function getUseOptions() {
  if (flag) return { storageState: 'session.data' }
}
export default defineConfig({ testDir: 'e2e', use: getUseOptions() })
