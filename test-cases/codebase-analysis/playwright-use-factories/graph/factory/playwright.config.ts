import { defineConfig } from '@playwright/test'
const options = () => ({ storageState: 'session.data' })
const sharedUse = options()
export default defineConfig({ testDir: 'e2e', projects: [{ name: 'web', use: sharedUse }] })
