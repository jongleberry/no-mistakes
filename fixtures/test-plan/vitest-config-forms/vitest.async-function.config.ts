import { defineConfig } from 'vitest/config'

export default defineConfig(async () => ({
  test: {
    include: ['src/**/*.test.ts', 'checks/**/*.check.ts'],
    setupFiles: ['./vitest.setup.ts'],
  },
}))
