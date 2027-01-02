import { defineConfig } from '@playwright/test'
const getUseOptions = async function () {
  return { storageState: 'session.data' }
}
export default defineConfig({ testDir: 'e2e', use: getUseOptions() })
