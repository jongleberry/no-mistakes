let { defineConfig: configure } = require('@playwright/test')
configure = config => ({ ...config, name: 'web' })
module.exports = configure({ name: 'mobile', testDir: 'desktop' })
