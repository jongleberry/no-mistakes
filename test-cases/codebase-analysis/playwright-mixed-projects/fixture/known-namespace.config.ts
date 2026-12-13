import * as pw from 'playwright/test'
export default pw.defineConfig({ name: 'mobile', projects: [{ testDir: 'old' }] })
