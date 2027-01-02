import { defineConfig } from '@playwright/test'
const getUseOptions = () => ({ storageState: { cookies: [], origins: [] } })
export default defineConfig({ testDir: 'e2e', use: getUseOptions() })
