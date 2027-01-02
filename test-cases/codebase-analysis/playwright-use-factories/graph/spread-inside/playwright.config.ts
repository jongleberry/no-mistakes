import { defineConfig } from '@playwright/test'
function getUseOptions() {
  return { storageState: 'session.data', ...extra }
}
export default defineConfig({ testDir: 'e2e', use: getUseOptions() })
