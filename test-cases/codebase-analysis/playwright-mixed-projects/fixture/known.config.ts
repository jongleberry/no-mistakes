import { defineConfig as configure } from '@playwright/test'
const config = { name: 'mobile', projects: [{ testDir: 'old' }] }
config.projects = [{ testDir: 'new' }]
export default configure(config)
