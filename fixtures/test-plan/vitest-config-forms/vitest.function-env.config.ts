import { defineConfig } from 'vitest/config'

export default defineConfig(({ mode, command }) => ({
  define: { __DEV__: command === 'serve' && mode !== 'production' },
  test: {
    include: ['src/**/*.test.ts', 'checks/**/*.check.ts'],
    setupFiles: ['./vitest.setup.ts'],
  },
}))
