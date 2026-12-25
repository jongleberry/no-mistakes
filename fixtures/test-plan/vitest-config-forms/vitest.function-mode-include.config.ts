import { defineConfig } from 'vitest/config'

export default defineConfig(({ mode }) => ({
  test: {
    include: mode === 'checks' ? ['checks/**/*.check.ts'] : ['src/**/*.test.ts'],
  },
}))
