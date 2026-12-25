import { excluded } from '@acme/vitest-config'
import { configDefaults, defineConfig } from 'vitest/config'

export default defineConfig(({ mode }) => ({
  define: { __MODE__: JSON.stringify(mode) },
  test: {
    include: ['src/**/*.test.ts', 'checks/**/*.check.ts'],
    exclude: [...configDefaults.exclude, ...excluded],
    setupFiles: ['./vitest.setup.ts'],
  },
}))
