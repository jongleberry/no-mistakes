import { defineConfig } from '@playwright/test'
function getUseOptions() { if (flag) return { storageState: { cookies: [], origins: [] } }; if (other) return { storageState: 'session.data' }; return dynamic() }
export default defineConfig({ testDir: 'e2e', use: getUseOptions() })
