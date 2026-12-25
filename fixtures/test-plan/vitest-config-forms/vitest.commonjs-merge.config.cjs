const { defineConfig, mergeConfig } = require('vitest/config')
const { setups } = require('./presets/shared')

module.exports = mergeConfig(
  setups,
  defineConfig({
    test: { include: ['src/**/*.test.ts', 'checks/**/*.check.ts'] },
  }),
)
