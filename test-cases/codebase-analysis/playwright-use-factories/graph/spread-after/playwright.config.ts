import { defineConfig } from '@playwright/test'
const getUseOptions = () => ({ storageState: 'session.data' })
export default defineConfig({ testDir: 'e2e', use: { ...getUseOptions(), ...extra } })
