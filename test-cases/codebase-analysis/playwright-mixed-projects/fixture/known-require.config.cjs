const { defineConfig: configure } = require('@playwright/test')
module.exports = configure({ name: 'mobile', projects: [{ testDir: 'old' }] })
