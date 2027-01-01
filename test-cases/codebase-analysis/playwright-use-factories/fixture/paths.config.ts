import { defineConfig } from '@playwright/test'
function getUseOptions() { if (flag) return { storageState: 'auth.json' }; if (other) return { storageState: { cookies: [], origins: [] } }; return { storageState: 'other.json' } }
export default defineConfig({ testDir: 'e2e', use: getUseOptions() })
