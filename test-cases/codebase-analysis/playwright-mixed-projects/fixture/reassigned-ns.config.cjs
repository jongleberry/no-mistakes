let pw = require('@playwright/test')
pw = { defineConfig: config => ({ ...config, name: 'web' }) }
module.exports = pw.defineConfig({ name: 'mobile', testDir: 'desktop' })
