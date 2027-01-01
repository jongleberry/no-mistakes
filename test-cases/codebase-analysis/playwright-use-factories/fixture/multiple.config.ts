import { defineConfig } from '@playwright/test'
function getUseOptions() { if (flag) return { storageState: { cookies: [], origins: [] } }; return { storageState: { cookies: [], origins: [] } } }
export default defineConfig({ testDir: 'e2e', use: getUseOptions() })
