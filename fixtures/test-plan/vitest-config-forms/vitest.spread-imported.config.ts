import { defineConfig } from 'vitest/config'
import { setups } from './presets/shared'

export default defineConfig({
  ...setups,
  test: {
    ...setups.test,
    include: ['src/**/*.test.ts', 'checks/**/*.check.ts'],
  },
})
