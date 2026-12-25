import { defineConfig, mergeConfig } from 'vitest/config'
import { createBase } from '@acme/vitest-config'

export default mergeConfig(
  createBase('unit'),
  defineConfig({
    test: {
      include: ['src/**/*.test.ts', 'checks/**/*.check.ts'],
      setupFiles: ['./vitest.setup.ts'],
    },
  }),
)
