const path = require('path')
const { defineConfig } = require('vitest/config')

module.exports = defineConfig({
  root: path.join(__dirname, 'client'),
  test: { include: ['src/**/*.test.ts'] },
})
