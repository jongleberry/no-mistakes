import { defineConfig } from 'vitest/config'

export default defineConfig(({ mode }) => ({
  test: {
    include: ['src/**/*.test.ts', 'checks/**/*.check.ts'],
    setupFiles: mode === 'e2e' ? [] : ['./vitest.setup.ts'],
  },
}))
