import { defineConfig } from '@playwright/test'
function getUseOptions() {
  if (flag) {
    return { headless: false, storageState: 'session.data' }
  } else {
    return { storageState: 'session.data' }
  }
}
export default defineConfig({ testDir: 'e2e', use: { ...getUseOptions(), headless: true } })
