import { defineConfig } from 'vitest/config'

const base = {
  test: {
    include: ['src/**/*.test.ts', 'checks/**/*.check.ts'],
    setupFiles: ['./vitest.setup.ts'],
  },
}

if (process.env.WITHOUT_SETUP) delete base.test.setupFiles

export default defineConfig(base)
