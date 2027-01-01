import { defineConfig } from '@playwright/test'
const getUseOptions = () => { return { storageState: { cookies: [], origins: [] } } }
export default defineConfig({ testDir: 'e2e', use: getUseOptions() })
