const pw = require('@playwright/test')
const alias = pw
alias.defineConfig = config => ({ ...config, name: 'web' })
module.exports = pw.defineConfig({ name: 'mobile', testDir: 'desktop' })
